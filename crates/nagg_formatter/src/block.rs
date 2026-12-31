//! Statements in a block, with the blank lines and comments between them.

use nagg_ast::{
    MatchBranch, Property, PropertyAccessor, PropertyDelegate, Ranged, Stmt, StmtAnnotation,
    Superclass, TextRange, TextSize,
};

use crate::formatter::Formatter;

#[derive(Clone, Copy)]
pub(crate) enum BlockItem<'a> {
    Statement(&'a Stmt),
    /// The `extends` in the header of a class, which moves into its body.
    Superclass(&'a Superclass),
    /// What follows the `:` of a variable.
    Property {
        property: &'a Property,
        /// The variable up to the `:`.
        variable: TextRange,
    },
    Delegate {
        delegate: &'a PropertyDelegate,
        is_last: bool,
    },
    Accessor(&'a PropertyAccessor),
    MatchAnnotation(&'a StmtAnnotation),
    MatchPass(TextRange),
    MatchBranch(&'a MatchBranch),
}

impl Ranged for BlockItem<'_> {
    fn range(&self) -> TextRange {
        match self {
            Self::Statement(statement) => statement.range(),
            Self::Superclass(superclass) => superclass.range,
            // The lines above the first accessor belong to the property.
            Self::Property { property, variable } => {
                TextRange::new(variable.end(), property.range.end())
            }
            Self::Delegate { delegate, .. } => delegate.range,
            Self::Accessor(accessor) => accessor.range,
            Self::MatchAnnotation(annotation) => annotation.range,
            Self::MatchPass(range) => *range,
            Self::MatchBranch(branch) => branch.range,
        }
    }
}

impl<'a> BlockItem<'a> {
    pub(crate) fn annotation(&self) -> Option<&'a StmtAnnotation> {
        match self {
            Self::Statement(Stmt::Annotation(annotation)) => Some(annotation),
            Self::MatchAnnotation(annotation) => Some(annotation),
            _ => None,
        }
    }

    /// Whether blank lines have to surround the item.
    fn is_definition(&self) -> bool {
        match self {
            Self::Statement(Stmt::Function(function)) => function.body.is_some(),
            Self::Statement(Stmt::Class(_)) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockScope {
    /// The top level of a script.
    Script,
    Class,
    Function,
}

impl BlockScope {
    /// Number of blank lines around classes and functions.
    fn blank_lines(self) -> usize {
        match self {
            Self::Script => 2,
            Self::Class | Self::Function => 1,
        }
    }
}

/// A line between two statements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gap {
    Blank,
    Comment(usize),
}

impl Formatter<'_> {
    /// Writes `items`, the block after `header`, at the current level. Returns the last source line of the block,
    /// including comments after the last statement.
    pub(crate) fn block(
        &mut self,
        items: &[BlockItem],
        scope: BlockScope,
        header: Option<TextRange>,
    ) -> usize {
        let ends_lambda = self.ends_lambda;
        // Only the block of a script without any code has no items.
        let block_start = items.first().map(Ranged::start).unwrap_or_default();
        let mut previous_line = header.map_or(0, |header| self.line(header.end()));
        let block_indentation = self.block_indentation(header, block_start);
        let mut previous: Option<&BlockItem> = None;
        let mut annotations: Vec<&StmtAnnotation> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            self.ends_lambda = ends_lambda && index + 1 == items.len();
            let attached_annotation = item
                .annotation()
                .filter(|annotation| self.is_attached(annotation, items.get(index + 1), scope));
            if let Some(annotation) = attached_annotation {
                annotations.push(annotation);
            }

            // Blank lines go before the first annotation of a statement.
            let is_annotated = annotations.len() > usize::from(attached_annotation.is_some());
            if !is_annotated {
                let mut gap = self.gap(previous_line, self.line(item.start()));
                if let Some(previous) = previous {
                    if previous.is_definition() {
                        separate_from_previous(&mut gap, scope.blank_lines());
                    }
                    if item.is_definition() {
                        separate_from_next(&mut gap, scope.blank_lines());
                    }
                } else {
                    remove_leading_blanks(&mut gap);
                }
                self.write_gap(&gap);
            }
            if attached_annotation.is_some() {
                continue;
            }

            previous_line = self.annotated_item(&annotations, item);
            self.keep_on_first_line(item, scope);
            annotations.clear();
            previous = Some(item);
        }
        for annotation in annotations {
            self.start_statement();
            self.annotation(annotation);
            previous_line = self.line(annotation.end());
        }
        self.ends_lambda = ends_lambda;

        if ends_lambda && let Some(last) = items.last() {
            self.keep_comments_in_lambda(block_indentation, last.end());
            return previous_line;
        }
        let end_line = self.block_end_line(previous_line, block_indentation);
        let mut gap = self.gap(previous_line, end_line);
        while gap.last() == Some(&Gap::Blank) {
            gap.pop();
        }
        self.write_gap(&gap);
        end_line - 1
    }

    /// Keeps comments that only count for their own line on the first line of a
    /// statement: documentation, and gdlint's comments.
    fn keep_on_first_line(&mut self, item: &BlockItem, scope: BlockScope) {
        let BlockItem::Statement(statement) = item else {
            return;
        };
        let start = statement.start();
        let comment = self.comments.first_after(start);
        if comment == self.comments.len() || self.comments.line(comment) != self.line(start) {
            return;
        }
        let text = self.comments.text(comment);
        // Comments in an enum are for its elements.
        let is_documentation = scope != BlockScope::Function
            && !matches!(statement, Stmt::Enum(_))
            && text.starts_with("##");
        let end = match statement {
            Stmt::Function(function) => function.header_end,
            _ => statement.end(),
        };
        // Before the end, it can be for a lambda in the statement.
        let is_gdlint = text.contains("gdlint:") && self.comments.range(comment).start() >= end;
        if is_documentation || is_gdlint {
            let line = self.output.line_at(start);
            self.output.move_comment(comment, line);
        }
    }

    pub(crate) fn write_gap_between(&mut self, previous_line: usize, next_line: usize) {
        let gap = self.gap(previous_line, next_line);
        self.write_gap(&gap);
    }

    fn gap(&self, previous_line: usize, next_line: usize) -> Vec<Gap> {
        let mut gap = Vec::new();
        let mut comment = self.comments.first_from_line(previous_line + 1);
        if let Some(last_lambda_comment) = self.output.last_lambda_comment() {
            comment = comment.max(last_lambda_comment + 1);
        }
        for line in previous_line + 1..next_line {
            while comment < self.comments.len() && self.comments.line(comment) < line {
                comment += 1;
            }
            if comment < self.comments.len()
                && self.comments.line(comment) == line
                && self.comments.is_own_line(comment)
            {
                gap.push(Gap::Comment(comment));
            } else if gap.last() != Some(&Gap::Blank) {
                gap.push(Gap::Blank);
            }
        }
        gap
    }

    fn write_gap(&mut self, gap: &[Gap]) {
        let level = self.level;
        for line in gap {
            match line {
                Gap::Blank => {
                    self.level = 0;
                    self.start_statement();
                }
                Gap::Comment(comment) => {
                    // Comments at the very start of a line stay there.
                    let start = self.comments.range(*comment).start();
                    let is_at_line_start =
                        self.line_index.line_start(self.comments.line(*comment)) == start;
                    self.level = if is_at_line_start { 0 } else { level };
                    self.start_statement();
                    let text = self.comments.text(*comment);
                    self.token(start, text);
                }
            }
        }
        self.level = level;
    }

    /// The first line that isn't part of a block any more. Comments after the
    /// last statement are part of it if they are indented deeply enough. Blank
    /// lines at the end of the block aren't part of it.
    fn block_end_line(&self, last_line: usize, block_indentation: usize) -> usize {
        // The line after the last newline has no text.
        let line_count = self.line_index.line_count() - usize::from(self.source.ends_with('\n'));
        if last_line >= line_count || self.level == 0 {
            return line_count + 1;
        }
        let mut end_line = last_line + 1;
        while end_line <= line_count {
            let line = &self.source[self.line_index.line_range(end_line)];
            let is_part = match line.trim_start().bytes().next() {
                None => true,
                Some(b'#') => indentation_width(line) >= block_indentation,
                Some(_) => false,
            };
            if !is_part {
                break;
            }
            end_line += 1;
        }
        while end_line > last_line + 1
            && self.source[self.line_index.line_range(end_line - 1)]
                .trim()
                .is_empty()
        {
            end_line -= 1;
        }
        end_line
    }

    /// Indentation in the source that a line needs to be part of a block.
    fn block_indentation(&self, header: Option<TextRange>, first_statement: TextSize) -> usize {
        let line_range = self.line_index.line_range(self.line(first_statement));
        let indentation = indentation_width(&self.source[line_range]);
        let before = TextRange::new(line_range.start(), first_statement);
        if self.source[before].trim().is_empty() {
            indentation
        } else {
            // The block starts on the last line of its header, so any line that
            // is indented deeper than the first line belongs to it.
            let header_line = self.line(header.map_or(first_statement, TextRange::start));
            indentation_width(&self.source[self.line_index.line_range(header_line)]) + 1
        }
    }

    /// Keeps comments after the last statement of a lambda with it.
    ///
    /// What follows the lambda has to go on the line of its last statement, so
    /// these comments are only put in once that has been written.
    fn keep_comments_in_lambda(&mut self, block_indentation: usize, last_end: TextSize) {
        let mut comment = self.comments.first_after(last_end);
        let mut position = last_end;
        let mut is_after_comma = false;
        if let Some(last_lambda_comment) = self.output.last_lambda_comment()
            && last_lambda_comment >= comment
        {
            comment = last_lambda_comment + 1;
            position = self.comments.range(last_lambda_comment).end();
        }
        while comment < self.comments.len() {
            let range = self.comments.range(comment);
            let between = &self.source[TextRange::new(position, range.start())];
            if !between
                .chars()
                .all(|character| character.is_whitespace() || character == ',')
            {
                break;
            }
            is_after_comma |= between.contains(',');
            position = range.end();
            if self.comments.is_own_line(comment) {
                let line = self.comments.line(comment);
                let indentation = indentation_width(&self.source[self.line_index.line_range(line)]);
                if indentation < block_indentation
                    || (is_after_comma && self.next_code_indentation(line) == Some(indentation))
                {
                    break;
                }
                self.output.add_lambda_comment(comment, self.level);
            }
            comment += 1;
        }
    }

    /// Indentation of the first line after `line` that isn't blank or a
    /// comment.
    fn next_code_indentation(&self, line: usize) -> Option<usize> {
        (line + 1..=self.line_index.line_count())
            .map(|line| &self.source[self.line_index.line_range(line)])
            .find(|line| !matches!(line.trim_start().bytes().next(), None | Some(b'#')))
            .map(indentation_width)
    }
}

/// Columns a line is indented by. Tabs count as four, so that comments that
/// are indented differently from the code can be compared with it.
fn indentation_width(line: &str) -> usize {
    let mut width = 0;
    for byte in line.bytes() {
        match byte {
            b'\t' => width = (width / 4 + 1) * 4,
            b' ' => width += 1,
            _ => break,
        }
    }
    width
}

/// Makes sure that there are `count` blank lines at the start of `gap`.
fn separate_from_previous(gap: &mut Vec<Gap>, count: usize) {
    let existing = usize::from(gap.first() == Some(&Gap::Blank));
    gap.splice(0..0, std::iter::repeat_n(Gap::Blank, count - existing));
}

/// Makes sure that there are `count` blank lines before the comments at the end
/// of `gap`.
fn separate_from_next(gap: &mut Vec<Gap>, count: usize) {
    let (position, existing) = match gap.iter().rposition(|line| *line == Gap::Blank) {
        Some(0) => (0, 1),
        Some(last) if gap[last - 1] == Gap::Blank => (last, 2),
        Some(last) => (last, 1),
        None => (0, 0),
    };
    gap.splice(
        position..position,
        std::iter::repeat_n(Gap::Blank, count.saturating_sub(existing)),
    );
}

fn remove_leading_blanks(gap: &mut Vec<Gap>) {
    let blanks = gap.iter().take_while(|line| **line == Gap::Blank).count();
    gap.drain(..blanks);
}
