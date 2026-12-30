use nagg_ast::{Comment, Ranged, TextRange, TextSize};
use nagg_source_file::LineIndex;

pub(crate) struct Comments<'src> {
    source: &'src str,
    comments: &'src [Comment],
    lines: Vec<usize>,
    /// Start of each comment that has a line of its own.
    own_line_starts: Vec<TextSize>,
}

impl<'src> Comments<'src> {
    pub(crate) fn new(
        source: &'src str,
        comments: &'src [Comment],
        line_index: &LineIndex,
    ) -> Self {
        Self {
            source,
            comments,
            lines: comments
                .iter()
                .map(|comment| line_index.line(comment.start()))
                .collect(),
            own_line_starts: comments
                .iter()
                .filter(|comment| comment.is_own_line)
                .map(Ranged::start)
                .collect(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.comments.len()
    }

    pub(crate) fn text(&self, comment: usize) -> &'src str {
        self.source[self.comments[comment].range].trim_end()
    }

    pub(crate) fn range(&self, comment: usize) -> TextRange {
        self.comments[comment].range
    }

    pub(crate) fn line(&self, comment: usize) -> usize {
        self.lines[comment]
    }

    pub(crate) fn is_own_line(&self, comment: usize) -> bool {
        self.comments[comment].is_own_line
    }

    pub(crate) fn positions(&self) -> impl Iterator<Item = (usize, TextSize)> {
        self.comments.iter().map(Ranged::start).enumerate()
    }

    /// The first comment on `line` or later.
    pub(crate) fn first_from_line(&self, line: usize) -> usize {
        self.lines.partition_point(|other| *other < line)
    }

    /// The first comment at or after `position`.
    pub(crate) fn first_after(&self, position: TextSize) -> usize {
        self.comments
            .partition_point(|comment| comment.start() < position)
    }

    /// Whether a documentation comment follows code on its line.
    pub(crate) fn has_documentation_in(&self, range: TextRange) -> bool {
        (self.first_after(range.start())..self.first_after(range.end()))
            .any(|comment| !self.is_own_line(comment) && self.text(comment).starts_with("##"))
    }

    pub(crate) fn has_own_line_in(&self, range: TextRange) -> bool {
        let index = self
            .own_line_starts
            .partition_point(|start| *start < range.start());
        self.own_line_starts
            .get(index)
            .is_some_and(|start| *start < range.end())
    }
}
