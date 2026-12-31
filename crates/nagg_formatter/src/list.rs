use nagg_ast::{Ranged, TextRange, TextSize};

use crate::formatter::{Formatter, Suffix};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Brackets {
    pub(crate) open: &'static str,
    pub(crate) close: &'static str,
    /// From the opening to the closing bracket.
    pub(crate) range: TextRange,
    pub(crate) has_trailing_comma: bool,
    /// Whether every element has to be on a line of its own.
    pub(crate) is_split: bool,
}

impl Brackets {
    fn new(
        open: &'static str,
        close: &'static str,
        range: TextRange,
        has_trailing_comma: bool,
    ) -> Self {
        Self {
            open,
            close,
            range,
            has_trailing_comma,
            is_split: has_trailing_comma,
        }
    }

    pub(crate) fn parentheses(range: TextRange, has_trailing_comma: bool) -> Self {
        Self::new("(", ")", range, has_trailing_comma)
    }

    pub(crate) fn square(range: TextRange, has_trailing_comma: bool) -> Self {
        Self::new("[", "]", range, has_trailing_comma)
    }

    pub(crate) fn braces(range: TextRange, has_trailing_comma: bool) -> Self {
        Self::new("{", "}", range, has_trailing_comma)
    }
}

/// Position of a closing bracket or `:` that ends `range`.
pub(crate) fn last_character(range: TextRange) -> TextSize {
    range.end() - TextSize::new(1)
}

impl Formatter<'_> {
    /// Writes a list on one line if it fits. If not, its elements go on an
    /// indented line of their own, or on one line each if that is too long too.
    /// A trailing comma asks for the last layout.
    pub(crate) fn list<T: Ranged>(
        &mut self,
        mut brackets: Brackets,
        elements: &[T],
        suffix: Suffix,
        write_element: impl Fn(&mut Self, &T, Suffix),
    ) {
        // Such a comment would apply to more elements on a shared line.
        brackets.is_split |= self.comments.has_suppression_in(brackets.range);
        let write_flat = |formatter: &mut Self| {
            if brackets.is_split && !formatter.is_forced_flat() {
                formatter.fail();
            }
            formatter.token(brackets.range.start(), brackets.open);
            formatter.flat_elements(elements, &write_element);
            if brackets.has_trailing_comma {
                formatter.write(",");
            }
            formatter.token(last_character(brackets.range), brackets.close);
        };
        if self.is_flat() {
            write_flat(self);
        } else if !self.try_flat(brackets.range, suffix.width, write_flat) {
            self.expanded_list(brackets, elements, write_element);
        }
    }

    pub(crate) fn expanded_list<T: Ranged>(
        &mut self,
        brackets: Brackets,
        elements: &[T],
        write_element: impl Fn(&mut Self, &T, Suffix),
    ) {
        self.token(brackets.range.start(), brackets.open);
        if elements.is_empty() {
            self.break_line();
            self.token(last_character(brackets.range), brackets.close);
            return;
        }

        self.indented(|formatter| {
            formatter.break_line();
            let fits_on_one_line = !brackets.is_split
                && formatter.try_flat(brackets.range, 0, |formatter| {
                    formatter.flat_elements(elements, &write_element);
                });
            if fits_on_one_line {
                return;
            }
            for (index, element) in elements.iter().enumerate() {
                if index > 0 {
                    formatter.break_line();
                }
                let has_comma = index + 1 < elements.len() || brackets.has_trailing_comma;
                let suffix = Suffix {
                    width: usize::from(has_comma),
                    is_enclosed: elements.len() == 1,
                    ..Suffix::default()
                };
                write_element(formatter, element, suffix);
                if has_comma {
                    formatter.write(",");
                }
            }
        });

        // A comma ends the lambda, which frees the bracket to go anywhere.
        if !self.can_break_line() {
            self.write(",");
        }
        self.break_line();
        self.token(last_character(brackets.range), brackets.close);
    }

    fn flat_elements<T>(&mut self, elements: &[T], write_element: impl Fn(&mut Self, &T, Suffix)) {
        for (index, element) in elements.iter().enumerate() {
            if self.has_failed() {
                return;
            }
            if index > 0 {
                self.write(", ");
            }
            write_element(self, element, Suffix::default());
        }
    }
}
