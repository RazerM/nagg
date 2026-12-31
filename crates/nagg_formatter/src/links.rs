//! Attributes, method calls and subscripts that follow each other, such as
//! `a.b(c)[d].e`.

use std::ops::RangeInclusive;

use nagg_ast::visitor::{Visitor, walk_expression};
use nagg_ast::{Expr, ExprAttribute, ExprCall, ExprSubscript, Ranged, TextRange};

use crate::formatter::{Formatter, Suffix};
use crate::list::last_character;

#[derive(Clone, Copy)]
enum Link<'a> {
    Attribute(&'a ExprAttribute),
    Call(&'a ExprCall),
    Subscript(&'a ExprSubscript),
}

/// Part of a chain to keep on one line, such as `actor.skeleton.get_bone_count()`.
struct Segment<'a> {
    /// The first expression. The other segments start with an attribute.
    base: Option<&'a Expr>,
    links: &'a [Link<'a>],
}

impl Segment<'_> {
    fn is_empty(&self) -> bool {
        self.base.is_none() && self.links.is_empty()
    }

    fn range(&self) -> TextRange {
        let start = match (self.base, self.links.first()) {
            (Some(base), _) => base.start(),
            (None, Some(Link::Attribute(attribute))) => attribute.attribute.start(),
            (None, _) => unreachable!("segments without a base start with an attribute"),
        };
        let end = match (self.links.last(), self.base) {
            (Some(Link::Attribute(attribute)), _) => attribute.range.end(),
            (Some(Link::Call(call)), _) => call.range.end(),
            (Some(Link::Subscript(subscript)), _) => subscript.range.end(),
            (None, Some(base)) => base.end(),
            (None, None) => unreachable!("segments aren't empty"),
        };
        TextRange::new(start, end)
    }
}

impl Formatter<'_> {
    /// Tries to fit the chain on one line, then prefers to break between
    /// calls before splitting individual calls.
    ///
    /// For short chains and bare statements, splitting the last call takes
    /// priority because it can avoid an extra pair of parentheses.
    pub(crate) fn link_chain(&mut self, expression: &Expr, suffix: Suffix) {
        let is_bare_statement = suffix.is_bare_statement;
        let suffix = Suffix {
            is_bare_statement: false,
            ..suffix
        };
        if self.is_flat() {
            self.flat_link(expression);
            return;
        }
        if suffix.split.is_none()
            && self.try_flat(expression.range(), suffix.width, |formatter| {
                formatter.flat_link(expression);
            })
        {
            return;
        }

        let (base, links) = collect_links(expression);
        if let Expr::Subscript(subscript) = expression
            && !is_attribute_chain(expression)
        {
            self.subscript(
                &Segment {
                    base: Some(base),
                    links: &links,
                },
                subscript,
                suffix,
            );
            return;
        }

        let range = expression.range();
        let may_split_brackets = suffix.split.is_none() && !self.is_known_to_split(range, suffix);
        let is_long_chain = continued_brackets(base, &links) > 1;
        if may_split_brackets && !is_long_chain {
            let is_call = |link: &Link| matches!(link, Link::Call(_));
            let last_call = links.iter().rposition(is_call).map_or(0, |index| index + 1);
            let has_several_calls = links.iter().filter(|link| is_call(link)).count() > 1;
            let width = suffix.width;
            if self.split_one_link(expression, base, &links, last_call..=links.len(), width)
                || (has_several_calls && self.split_between_segments(base, &links, range, suffix))
                || self.split_one_link(expression, base, &links, 0..=last_call, width)
            {
                return;
            }
        }
        let may_split_last_link = contains_lambda(expression)
            || (may_split_brackets
                && (!is_long_chain || is_bare_statement)
                && !self.has_forced_split(expression));
        if may_split_last_link {
            let checkpoint = self.checkpoint();
            let first_line = self.output.current_line();
            if self.split_last_link(expression, suffix)
                && (contains_lambda(expression) || self.lines_fit(first_line, suffix.width))
            {
                return;
            }
            self.restore(checkpoint);
            self.remember_split(range, suffix);
        }
        self.split_segments(base, &links, range, suffix);
    }

    fn flat_link(&mut self, expression: &Expr) {
        if self.has_failed() {
            return;
        }
        match expression {
            Expr::Attribute(attribute) => {
                self.flat_link(&attribute.value);
                self.write(".");
                self.source_token(attribute.attribute.range);
            }
            Expr::Call(call) if matches!(call.callee, Expr::Attribute(_)) => {
                self.flat_link(&call.callee);
                self.arguments(&call.arguments, Suffix::default());
            }
            Expr::Subscript(subscript) => {
                self.flat_link(&subscript.value);
                self.flat_index(subscript);
            }
            _ => self.expression(expression, Suffix::default()),
        }
    }

    fn flat_index(&mut self, subscript: &ExprSubscript) {
        self.token(subscript.bracket.start(), "[");
        self.standalone_expression(&subscript.index, Suffix::default());
        self.token(last_character(subscript.range), "]");
    }

    /// Tries the calls in `indices` from right to left. Index zero is the
    /// base of the chain. Each side of the split must fit on one line.
    fn split_one_link(
        &mut self,
        expression: &Expr,
        base: &Expr,
        links: &[Link],
        indices: RangeInclusive<usize>,
        suffix_width: usize,
    ) -> bool {
        let checkpoint = self.checkpoint();
        for index in indices.rev() {
            let call = match index.checked_sub(1).map(|index| links[index]) {
                Some(Link::Call(call)) if !call.arguments.arguments.is_empty() => Some(call),
                None if has_brackets(base) => None,
                _ => continue,
            };
            let end = call.map_or(base.end(), |call| call.range.end());
            let after = TextRange::new(end, expression.end());
            let write_after = |formatter: &mut Self| formatter.flat_links(&links[index..]);
            let Some(after_width) = self.flat_width(after, write_after) else {
                continue;
            };
            let suffix = Suffix::of_width(after_width + suffix_width);
            if let Some(call) = call {
                let before = &call.callee;
                if !self.try_flat(before.range(), 1, |formatter| formatter.flat_link(before)) {
                    continue;
                }
                self.arguments(&call.arguments, suffix);
            } else {
                self.expression(base, suffix);
            }
            if self.try_flat(after, suffix_width, write_after) {
                return true;
            }
            self.restore(checkpoint);
        }
        false
    }

    /// Measures the width without a line limit. A forced break returns `None`.
    fn flat_width(
        &mut self,
        range: TextRange,
        write_contents: impl FnOnce(&mut Self),
    ) -> Option<usize> {
        let checkpoint = self.checkpoint();
        let start = self.output.column();
        let is_flat = self.try_flat_with_limit(usize::MAX, range, write_contents);
        let width = self.output.column() - start;
        self.restore(checkpoint);
        is_flat.then_some(width)
    }

    fn flat_links(&mut self, links: &[Link]) {
        for link in links {
            match link {
                Link::Attribute(attribute) => {
                    self.write(".");
                    self.source_token(attribute.attribute.range);
                }
                Link::Call(call) => self.arguments(&call.arguments, Suffix::default()),
                Link::Subscript(subscript) => self.flat_index(subscript),
            }
        }
    }

    /// Splits the arguments of the last call, or the last index, keeping
    /// everything before it on one line. Returns whether that is possible.
    fn split_last_link(&mut self, expression: &Expr, suffix: Suffix) -> bool {
        let before = match expression {
            Expr::Call(call) if !contains_lambda(&call.callee) => &call.callee,
            Expr::Subscript(subscript) => &subscript.value,
            _ => return false,
        };
        if !self.try_forced_flat(before.range(), |formatter| formatter.flat_link(before)) {
            return false;
        }
        match expression {
            Expr::Call(call) => self.arguments(&call.arguments, suffix),
            Expr::Subscript(subscript) => self.split_index(subscript, suffix),
            _ => unreachable!("other expressions have no last link to split"),
        }
        true
    }

    fn split_index(&mut self, subscript: &ExprSubscript, suffix: Suffix) {
        self.token(subscript.bracket.start(), "[");
        self.enclosed_expression(
            &subscript.index,
            TextRange::new(subscript.bracket.start(), subscript.range.end()),
            suffix,
        );
        self.token(last_character(subscript.range), "]");
    }

    /// Whether something in a chain needs more than one line regardless of the
    /// width, which rules out keeping the start of the chain on one line.
    fn has_forced_split(&mut self, expression: &Expr) -> bool {
        let checkpoint = self.checkpoint();
        let is_flat = self.try_flat_with_limit(usize::MAX, expression.range(), |formatter| {
            formatter.flat_link(expression);
        });
        self.restore(checkpoint);
        !is_flat
    }

    /// Tries to fit the chain on one indented line, then one line per segment.
    /// Rolls back if any segment needs a line break.
    fn split_between_segments(
        &mut self,
        base: &Expr,
        links: &[Link],
        range: TextRange,
        suffix: Suffix,
    ) -> bool {
        let segments = self.split_into_segments(base, links);
        let checkpoint = self.checkpoint();
        let mut fits = true;
        self.in_parentheses(range, suffix, |formatter, width| {
            if formatter.flat_segments(&segments, range, width) {
                return;
            }
            for (index, segment) in segments.iter().enumerate() {
                if index > 0 {
                    formatter.break_line();
                    formatter.write(".");
                }
                let is_last = index + 1 == segments.len();
                let width = if is_last { width } else { 0 };
                fits &= formatter.try_flat(segment.range(), width, |formatter| {
                    formatter.flat_segment(segment);
                });
            }
        });
        if !fits {
            self.restore(checkpoint);
        }
        fits
    }

    fn split_segments(&mut self, base: &Expr, links: &[Link], range: TextRange, suffix: Suffix) {
        let segments = self.split_into_segments(base, links);
        if let [segment] = segments.as_slice() {
            if !self.split_between_segments(base, links, range, suffix) {
                self.segment(segment, suffix);
            }
            return;
        }
        self.in_parentheses(range, suffix, |formatter, width| {
            if formatter.flat_segments(&segments, suffix.split.unwrap_or(range), width) {
                return;
            }
            for (index, segment) in segments.iter().enumerate() {
                if index > 0 {
                    formatter.break_line();
                    formatter.write(".");
                }
                let is_last = index + 1 == segments.len();
                let width = if is_last { width } else { 0 };
                formatter.segment(segment, Suffix::of_width(width));
            }
        });
    }

    /// Splits at dots after closing brackets and at comments on their own
    /// lines. In a chain of attributes alone, every dot starts a segment.
    fn split_into_segments<'a>(&self, base: &'a Expr, links: &'a [Link<'a>]) -> Vec<Segment<'a>> {
        let has_calls = links.iter().any(|link| !matches!(link, Link::Attribute(_)));
        let mut segments = Vec::new();
        let mut follows_call = has_closing_bracket(base);
        let mut base = Some(base);
        let mut start = 0;
        for (index, link) in links.iter().enumerate() {
            let Link::Attribute(attribute) = link else {
                follows_call = true;
                continue;
            };
            let has_comment = self.comments.has_own_line_in(TextRange::new(
                attribute.value.end(),
                attribute.attribute.start(),
            ));
            if follows_call || has_comment || !has_calls {
                segments.push(Segment {
                    base: base.take(),
                    links: &links[start..index],
                });
                start = index;
            }
            follows_call = false;
        }
        segments.push(Segment {
            base,
            links: &links[start..],
        });
        segments
    }

    fn flat_segments(&mut self, segments: &[Segment], range: TextRange, width: usize) -> bool {
        self.try_flat(range, width, |formatter| {
            for segment in segments {
                if segment.base.is_none() {
                    formatter.write(".");
                }
                formatter.flat_segment(segment);
            }
        })
    }

    fn segment(&mut self, segment: &Segment, suffix: Suffix) {
        let Some(last) = segment.links.last() else {
            if let Some(base) = segment.base {
                self.expression(base, suffix);
            }
            return;
        };
        let range = segment.range();
        if self.try_flat(range, suffix.width, |formatter| {
            formatter.flat_segment(segment);
        }) {
            return;
        }
        let before = Segment {
            base: segment.base,
            links: &segment.links[..segment.links.len() - 1],
        };
        match last {
            Link::Attribute(attribute) => {
                if !before.is_empty() {
                    self.segment(&before, Suffix::default());
                    self.write(".");
                }
                self.source_token(attribute.attribute.range);
            }
            Link::Call(call) => {
                let written = self.try_forced_flat(before.range(), |formatter| {
                    formatter.flat_segment(&before);
                });
                if !written {
                    self.segment(&before, Suffix::default());
                }
                self.arguments(&call.arguments, suffix);
            }
            Link::Subscript(subscript) => self.subscript(segment, subscript, suffix),
        }
    }

    /// Writes a segment that ends with `subscript` and doesn't fit on a line.
    fn subscript(&mut self, segment: &Segment, subscript: &ExprSubscript, suffix: Suffix) {
        self.segment(
            &Segment {
                base: segment.base,
                links: &segment.links[..segment.links.len() - 1],
            },
            Suffix::default(),
        );
        self.split_index(subscript, suffix);
    }

    fn flat_segment(&mut self, segment: &Segment) {
        if let Some(base) = segment.base {
            self.expression(base, Suffix::default());
        }
        for (index, link) in segment.links.iter().enumerate() {
            match link {
                Link::Attribute(attribute) => {
                    if index > 0 || segment.base.is_some() {
                        self.write(".");
                    }
                    self.source_token(attribute.attribute.range);
                }
                Link::Call(call) => self.arguments(&call.arguments, Suffix::default()),
                Link::Subscript(subscript) => self.flat_index(subscript),
            }
        }
    }

    // Both layouts of a chain format its arguments, so chains nested in each
    // other would take exponential time if every attempt were repeated.

    fn is_known_to_split(&self, range: TextRange, suffix: Suffix) -> bool {
        self.split_chains
            .contains(&(range, self.output.column(), suffix.width))
    }

    fn remember_split(&mut self, range: TextRange, suffix: Suffix) {
        self.split_chains
            .insert((range, self.output.column(), suffix.width));
    }
}

fn has_brackets(expression: &Expr) -> bool {
    match expression {
        Expr::Call(call) => !call.arguments.arguments.is_empty(),
        Expr::Array(_) | Expr::Dictionary(_) | Expr::Paren(_) => true,
        _ => false,
    }
}

fn has_closing_bracket(expression: &Expr) -> bool {
    matches!(
        expression,
        Expr::Call(_) | Expr::Array(_) | Expr::Dictionary(_) | Expr::Paren(_)
    )
}

/// Counts closing brackets followed by a dot, as in `items.filter(test).size()`.
/// An initial array or dictionary literal doesn't count towards the chain length.
fn continued_brackets(base: &Expr, links: &[Link]) -> usize {
    let mut follows_brackets = matches!(base, Expr::Call(_) | Expr::Paren(_));
    let mut count = 0;
    for link in links {
        let is_attribute = matches!(link, Link::Attribute(_));
        count += usize::from(is_attribute && follows_brackets);
        follows_brackets = !is_attribute;
    }
    count
}

/// Returns the first expression of a chain and what follows it, in order.
fn collect_links(expression: &Expr) -> (&Expr, Vec<Link<'_>>) {
    let mut links = Vec::new();
    let mut base = expression;
    loop {
        base = match base {
            Expr::Attribute(attribute) => {
                links.push(Link::Attribute(attribute));
                &attribute.value
            }
            Expr::Call(call) if matches!(call.callee, Expr::Attribute(_)) => {
                links.push(Link::Call(call));
                &call.callee
            }
            Expr::Subscript(subscript) => {
                links.push(Link::Subscript(subscript));
                &subscript.value
            }
            _ => break,
        };
    }
    links.reverse();
    (base, links)
}

/// Whether an expression is a chain with at least one attribute.
pub(crate) fn is_attribute_chain(expression: &Expr) -> bool {
    match expression {
        Expr::Attribute(_) => true,
        Expr::Call(call) => matches!(call.callee, Expr::Attribute(_)),
        Expr::Subscript(subscript) => is_attribute_chain(&subscript.value),
        _ => false,
    }
}

pub(crate) fn contains_lambda(expression: &Expr) -> bool {
    struct LambdaFinder(bool);

    impl<'ast> Visitor<'ast> for LambdaFinder {
        fn visit_expression(&mut self, expression: &'ast Expr) {
            if matches!(expression, Expr::Lambda(_)) {
                self.0 = true;
            }
            if !self.0 {
                walk_expression(self, expression);
            }
        }
    }

    let mut finder = LambdaFinder(false);
    finder.visit_expression(expression);
    finder.0
}
