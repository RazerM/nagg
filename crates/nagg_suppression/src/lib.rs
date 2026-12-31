//! Comments that turn off rules or formatting for a part of a script.
//!
//! ```gdscript
//! # nagg: ignore[function-name] The next statement, without its body.
//! var Example = 1  # nagg: ignore[class-variable-name] This line.
//! # nagg: disable[max-line-length] From here to the matching comment.
//! # nagg: enable[max-line-length]
//! # nagg: file-ignore[max-returns] The whole script.
//! ```
//!
//! This crate finds out which lines a comment applies to, and leaves it to the
//! linter and the formatter to inspect the names.

mod comment;
mod headers;

use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};

use nagg_parser::Parsed;
use nagg_source_file::LineIndex;
use text_size::TextRange;

pub use comment::{Action, SuppressionComment, SuppressionError, SuppressionErrorKind};
pub use headers::{Header, headers};

/// The lines that a comment applies to.
#[derive(Clone, Debug)]
pub struct Suppression {
    pub comment: SuppressionComment,
    /// The `enable` comment that belongs to a `disable` comment.
    pub end: Option<SuppressionComment>,
    pub lines: RangeInclusive<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Suppressions {
    /// In the order of the comments.
    pub suppressions: Vec<Suppression>,
    pub errors: Vec<SuppressionError>,
}

impl Suppressions {
    pub fn from_source(source: &str, parsed: &Parsed, line_index: &LineIndex) -> Self {
        // Nearly all scripts don't have any of these comments.
        if memchr::memmem::find(source.as_bytes(), b"nagg:").is_none() {
            return Self::default();
        }
        let mut builder = Builder {
            source,
            line_index,
            headers: headers(&parsed.module, source),
            first_lines: OnceCell::new(),
            open: Vec::new(),
            result: Self::default(),
        };
        for comment in &parsed.comments {
            let line = line_index.line(comment.range.start());
            for suppression in comment::parse_comment(source, *comment, line) {
                match suppression {
                    Ok(suppression) => builder.add(suppression),
                    Err(error) => builder.result.errors.push(error),
                }
            }
        }
        builder.finish()
    }
}

struct Builder<'a> {
    source: &'a str,
    line_index: &'a LineIndex,
    headers: Vec<Header>,
    /// By the line that the headers end on, the first line that one of them
    /// starts on.
    first_lines: OnceCell<HashMap<usize, usize>>,
    /// `disable` comments without an `enable` comment so far, as indices of
    /// their suppressions.
    open: Vec<usize>,
    result: Suppressions,
}

impl Builder<'_> {
    fn add(&mut self, comment: SuppressionComment) {
        let lines = match comment.action {
            Action::Ignore if comment.is_own_line => {
                comment.line
                    ..=last_ignored_line(self.source, &self.headers, self.line_index, comment.line)
            }
            Action::Ignore => self.first_line_of_statement(comment.line)..=comment.line,
            action if !comment.is_own_line => {
                self.error(SuppressionErrorKind::FollowsCode(action), comment.range);
                return;
            }
            Action::FileIgnore => {
                if !self.indentation(comment.line).is_empty() {
                    self.error(SuppressionErrorKind::IndentedFileIgnore, comment.range);
                    return;
                }
                1..=usize::MAX
            }
            Action::Disable => {
                self.open.push(self.result.suppressions.len());
                comment.line..=self.block_end(comment.line)
            }
            Action::Enable => {
                self.enable(comment);
                return;
            }
        };
        self.result.suppressions.push(Suppression {
            comment,
            end: None,
            lines,
        });
    }

    fn enable(&mut self, comment: SuppressionComment) {
        let position = self.open.iter().rposition(|index| {
            let start = &self.result.suppressions[*index];
            start.lines.contains(&comment.line)
                && self.indentation(start.comment.line) == self.indentation(comment.line)
                && self.sorted_names(&start.comment) == self.sorted_names(&comment)
        });
        let Some(position) = position else {
            self.error(SuppressionErrorKind::UnmatchedEnable, comment.range);
            return;
        };
        let suppression = &mut self.result.suppressions[self.open.remove(position)];
        suppression.lines = suppression.comment.line..=comment.line;
        suppression.end = Some(comment);
    }

    fn finish(mut self) -> Suppressions {
        for index in std::mem::take(&mut self.open) {
            let range = self.result.suppressions[index].comment.range;
            self.error(SuppressionErrorKind::UnmatchedDisable, range);
        }
        self.result.errors.sort_by_key(|error| error.range.start());
        self.result
    }

    fn error(&mut self, kind: SuppressionErrorKind, range: TextRange) {
        self.result.errors.push(SuppressionError { kind, range });
    }

    fn sorted_names(&self, comment: &SuppressionComment) -> Vec<&str> {
        let mut names: Vec<_> = comment
            .names
            .iter()
            .map(|range| &self.source[*range])
            .collect();
        names.sort_unstable();
        names
    }

    fn indentation(&self, line: usize) -> &str {
        let text = &self.source[self.line_index.line_range(line)];
        &text[..text.len() - text.trim_start().len()]
    }

    /// The first line of the statement or header that ends on `line`.
    fn first_line_of_statement(&self, line: usize) -> usize {
        let first_lines = self.first_lines.get_or_init(|| {
            let mut first_lines = HashMap::new();
            // Headers are sorted by where they start.
            for header in &self.headers {
                first_lines
                    .entry(self.line_index.line(header.range.end()))
                    .or_insert_with(|| self.line_index.line(header.range.start()));
            }
            first_lines
        });
        first_lines.get(&line).copied().unwrap_or(line)
    }

    /// The last line of the block that a comment is in, going by the
    /// indentation of the comment.
    fn block_end(&self, line: usize) -> usize {
        let indentation = self.indentation(line).len();
        self.headers[first_header_from_line(&self.headers, self.line_index, line)..]
            .iter()
            .map(|header| self.line_index.line(header.range.start()))
            .find(|line| self.indentation(*line).len() < indentation)
            .map_or(self.line_index.line_count(), |next_block| next_block - 1)
    }
}

/// A standalone `ignore` covers the next statement or block header. Inside
/// a statement it covers the next line of code. If no code follows, it
/// covers the remaining comments and blank lines.
pub fn last_ignored_line(
    source: &str,
    headers: &[Header],
    line_index: &LineIndex,
    comment_line: usize,
) -> usize {
    let next_line = (comment_line + 1..=line_index.line_count()).find(|line| {
        let text = source[line_index.line_range(*line)].trim_start();
        !text.is_empty() && !text.starts_with('#')
    });
    let Some(next_line) = next_line else {
        return line_index.line_count();
    };
    let first = first_header_from_line(headers, line_index, next_line);
    let starts_statement = headers.get(first).is_some_and(|header| {
        line_index.line(header.range.start()) == next_line
            && source[TextRange::new(line_index.line_start(next_line), header.range.start())]
                .trim()
                .is_empty()
    });
    if !starts_statement {
        return next_line;
    }
    let statement = statement_headers(headers, line_index, first);
    *header_lines(&headers[statement], line_index).end()
}

/// The first header that starts on `line` or later.
pub fn first_header_from_line(headers: &[Header], line_index: &LineIndex, line: usize) -> usize {
    let start = line_index.line_start(line);
    headers.partition_point(|header| header.range.start() < start)
}

/// The headers of the statement at `first`, with its annotations and
/// everything else that starts on the same lines, such as the body of
/// `if test: return`.
pub fn statement_headers(headers: &[Header], line_index: &LineIndex, first: usize) -> Range<usize> {
    let mut last = first;
    while headers[last].is_annotation && last + 1 < headers.len() {
        last += 1;
    }
    let mut last_line = *header_lines(&headers[first..=last], line_index).end();
    while let Some(next) = headers.get(last + 1)
        && line_index.line(next.range.start()) <= last_line
    {
        last += 1;
        last_line = last_line.max(line_index.line(next.range.end()));
    }
    first..last + 1
}

/// The lines from the first to the last of `headers`, which can't be empty.
pub fn header_lines(headers: &[Header], line_index: &LineIndex) -> RangeInclusive<usize> {
    let start = line_index.line(headers[0].range.start());
    let end = headers
        .iter()
        .map(|header| line_index.line(header.range.end()))
        .max()
        .unwrap_or(start);
    start..=end
}
