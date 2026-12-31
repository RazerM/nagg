//! The formatted text while it is being written.
//!
//! Every token copied from the source leaves a [`Marker`], which ties its
//! source position to the output line it ended up on. That is enough to put
//! comments back once the layout of the code around them is known.

use std::collections::HashMap;

use nagg_ast::TextSize;

use crate::comments::Comments;
use crate::options::FormatOptions;

pub(crate) type LineNumber = usize;

#[derive(Clone, Copy, Debug)]
struct Line {
    /// Where the line starts in [`Output::text`].
    start: usize,
    indentation: Indentation,
    starts_statement: bool,
    /// Whether the line starts with a parenthesis that isn't in the source.
    starts_with_added_parenthesis: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Indentation {
    Levels(usize),
    /// The line continues a multiline string.
    Verbatim,
}

/// Ties a source position to an output line.
#[derive(Clone, Copy, Debug)]
struct Marker {
    position: TextSize,
    line: LineNumber,
}

/// A comment that follows the last statement of a lambda.
#[derive(Clone, Copy, Debug)]
struct LambdaComment {
    comment: usize,
    levels: usize,
}

#[derive(Debug)]
pub(crate) struct Output {
    text: String,
    lines: Vec<Line>,
    markers: Vec<Marker>,
    lambda_comments: Vec<LambdaComment>,
    /// The lines of comments that don't go behind the token before them.
    moved_comments: HashMap<usize, LineNumber>,
    /// Width of the current line, including its indentation.
    column: usize,
    indent_width: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Snapshot {
    text: usize,
    lines: usize,
    markers: usize,
    lambda_comments: usize,
    column: usize,
}

impl Output {
    pub(crate) fn new(source_length: usize, indent_width: usize) -> Self {
        Self {
            text: String::with_capacity(source_length + source_length / 8),
            lines: Vec::with_capacity(source_length / 24),
            markers: Vec::with_capacity(source_length / 6),
            lambda_comments: Vec::new(),
            moved_comments: HashMap::new(),
            column: 0,
            indent_width,
        }
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.len(),
            lines: self.lines.len(),
            markers: self.markers.len(),
            lambda_comments: self.lambda_comments.len(),
            column: self.column,
        }
    }

    pub(crate) fn restore(&mut self, snapshot: Snapshot) {
        self.text.truncate(snapshot.text);
        self.lines.truncate(snapshot.lines);
        self.markers.truncate(snapshot.markers);
        self.lambda_comments.truncate(snapshot.lambda_comments);
        self.column = snapshot.column;
    }

    pub(crate) fn start_line(&mut self, levels: usize, starts_statement: bool) {
        self.lines.push(Line {
            start: self.text.len(),
            indentation: Indentation::Levels(levels),
            starts_statement,
            starts_with_added_parenthesis: false,
        });
        self.column = levels * self.indent_width;
    }

    pub(crate) fn write(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text_width(text);
    }

    /// Writes text whose line breaks have to be kept, such as a string.
    pub(crate) fn write_verbatim(&mut self, text: &str) {
        let mut lines = text.split('\n');
        self.write(lines.next().unwrap_or_default());
        for line in lines {
            self.lines.push(Line {
                start: self.text.len(),
                indentation: Indentation::Verbatim,
                starts_statement: false,
                starts_with_added_parenthesis: false,
            });
            self.column = 0;
            self.write(line);
        }
    }

    pub(crate) fn mark_added_parenthesis(&mut self) {
        if let Some(line) = self.lines.last_mut() {
            line.starts_with_added_parenthesis = true;
        }
    }

    pub(crate) fn mark(&mut self, position: TextSize) {
        debug_assert!(
            self.markers
                .last()
                .is_none_or(|marker| marker.position <= position),
            "tokens are written in source order"
        );
        self.markers.push(Marker {
            position,
            line: self.current_line(),
        });
    }

    /// The line of the token at `position` or, if there is none, the next one.
    pub(crate) fn line_at(&self, position: TextSize) -> LineNumber {
        let index = self
            .markers
            .partition_point(|marker| marker.position < position);
        self.markers
            .get(index)
            .map_or_else(|| self.current_line(), |marker| marker.line)
    }

    /// Puts a comment at the end of a line, instead of behind the token that it
    /// follows.
    pub(crate) fn move_comment(&mut self, comment: usize, line: LineNumber) {
        self.moved_comments.insert(comment, line);
    }

    pub(crate) fn add_lambda_comment(&mut self, comment: usize, levels: usize) {
        self.lambda_comments.push(LambdaComment { comment, levels });
    }

    /// Moves comments that have been kept inside a lambda, from
    /// `first_comment` on, to another level.
    pub(crate) fn align_lambda_comments(&mut self, first_comment: usize, levels: usize) {
        for comment in self.lambda_comments.iter_mut().rev() {
            if comment.comment < first_comment {
                break;
            }
            comment.levels = levels;
        }
    }

    pub(crate) fn last_lambda_comment(&self) -> Option<usize> {
        self.lambda_comments.last().map(|comment| comment.comment)
    }

    pub(crate) fn column(&self) -> usize {
        self.column
    }

    /// Leaves everything written to the current line so far out of its width.
    pub(crate) fn reset_column(&mut self) {
        self.column = self.indentation_width(self.current_line());
    }

    pub(crate) fn current_line(&self) -> LineNumber {
        self.lines.len() - 1
    }

    fn indentation_width(&self, line: LineNumber) -> usize {
        match self.lines[line].indentation {
            Indentation::Levels(levels) => levels * self.indent_width,
            Indentation::Verbatim => 0,
        }
    }

    /// The text of a line without its indentation.
    pub(crate) fn line_text(&self, line: LineNumber) -> &str {
        let end = self
            .lines
            .get(line + 1)
            .map_or(self.text.len(), |next| next.start);
        &self.text[self.lines[line].start..end]
    }

    pub(crate) fn line_width(&self, line: LineNumber) -> usize {
        self.indentation_width(line) + text_width(self.line_text(line))
    }

    pub(crate) fn is_at_line_start(&self) -> bool {
        self.line_text(self.current_line()).is_empty()
    }

    pub(crate) fn current_line_ends_with_opening_bracket(&self) -> bool {
        self.line_text(self.current_line()).ends_with(['(', '['])
    }

    /// Inserts comments that belong inside statements and returns the formatted
    /// script.
    pub(crate) fn finish(self, comments: &Comments, options: &FormatOptions) -> String {
        let insertions = self.place_comments(comments);
        let mut insertions = insertions.iter().peekable();
        let indent = options.indent.text();

        let mut formatted = String::with_capacity(self.text.len() * 5 / 4);
        let write_line = |formatted: &mut String, levels: usize, text: &str| {
            for _ in 0..levels {
                formatted.push_str(&indent);
            }
            formatted.push_str(text);
        };
        for (number, line) in self.lines.iter().enumerate() {
            while let Some(insertion) =
                insertions.next_if(|insertion| insertion.is_at(number, Placement::Before))
            {
                write_line(
                    &mut formatted,
                    insertion.levels,
                    comments.text(insertion.comment),
                );
                formatted.push('\n');
            }
            let text = self.line_text(number);
            match line.indentation {
                Indentation::Levels(levels) if !text.is_empty() => {
                    write_line(&mut formatted, levels, text);
                }
                _ => formatted.push_str(text),
            }
            while let Some(insertion) =
                insertions.next_if(|insertion| insertion.is_at(number, Placement::EndOfLine))
            {
                formatted.push_str("  ");
                formatted.push_str(comments.text(insertion.comment));
            }
            formatted.push('\n');
            while let Some(insertion) =
                insertions.next_if(|insertion| insertion.is_at(number, Placement::After))
            {
                write_line(
                    &mut formatted,
                    insertion.levels,
                    comments.text(insertion.comment),
                );
                formatted.push('\n');
            }
        }
        debug_assert!(insertions.next().is_none(), "every comment is written");
        formatted
    }

    /// Decides where comments inside statements go.
    ///
    /// A comment at the end of a line stays behind the token it follows. One on
    /// a line of its own goes above the token it precedes, provided the layout
    /// has that token on a new line.
    fn place_comments(&self, comments: &Comments) -> Vec<Insertion> {
        let mut insertions = Vec::new();
        let mut markers = self.markers.as_slice();
        let mut lambda_comments = self.lambda_comments.iter().peekable();
        let mut previous_line = 0;
        for (comment, position) in comments.positions() {
            let split = markers.partition_point(|marker| marker.position < position);
            if let Some(marker) = markers[..split].last() {
                previous_line = marker.line;
            }
            markers = &markers[split..];
            let next = markers.first();
            // Comments between statements are lines of the output already.
            if next.is_some_and(|marker| marker.position == position) {
                continue;
            }

            let mut insertion = Insertion {
                line: previous_line,
                placement: Placement::EndOfLine,
                levels: 0,
                comment,
            };
            if let Some(lambda_comment) =
                lambda_comments.next_if(|lambda_comment| lambda_comment.comment == comment)
            {
                insertion.placement = Placement::After;
                insertion.levels = lambda_comment.levels;
            } else if let Some(line) = self.moved_comments.get(&comment)
                && self
                    .lines
                    .get(line + 1)
                    .is_none_or(|next| next.indentation != Indentation::Verbatim)
            {
                insertion.line = *line;
            } else if comments.is_own_line(comment)
                && let Some(next) = next
                && next.line != previous_line
                && !self.lines[next.line].starts_statement
            {
                insertion.line = next.line;
                insertion.placement = Placement::Before;
                insertion.levels = self.levels_above(next.line);
            } else {
                // A comment behind the last operand goes behind a parenthesis
                // that has been added after it, because that is where it would
                // go the next time. It can't go inside a multiline string.
                while self.lines.get(insertion.line + 1).is_some_and(|line| {
                    line.starts_with_added_parenthesis || line.indentation == Indentation::Verbatim
                }) {
                    insertion.line += 1;
                }
            }
            insertions.push(insertion);
        }
        insertions.sort_by_key(|insertion| (insertion.line, insertion.placement));
        insertions
    }

    /// Indentation of a comment above `line`. A comment above a closing bracket
    /// is aligned with the contents of the brackets.
    fn levels_above(&self, line: LineNumber) -> usize {
        let levels = match self.lines[line].indentation {
            Indentation::Levels(levels) => levels,
            Indentation::Verbatim => 0,
        };
        levels + usize::from(self.line_text(line).starts_with([')', ']', '}']))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Placement {
    Before,
    EndOfLine,
    After,
}

#[derive(Clone, Copy, Debug)]
struct Insertion {
    line: LineNumber,
    placement: Placement,
    levels: usize,
    comment: usize,
}

impl Insertion {
    fn is_at(&self, line: LineNumber, placement: Placement) -> bool {
        self.line == line && self.placement == placement
    }
}

/// Number of columns `text` takes up. Tabs count as four, like gdtoolkit does.
pub(crate) fn text_width(text: &str) -> usize {
    if text.bytes().all(|byte| byte.is_ascii() && byte != b'\t') {
        text.len()
    } else {
        text.chars()
            .map(|character| if character == '\t' { 4 } else { 1 })
            .sum()
    }
}
