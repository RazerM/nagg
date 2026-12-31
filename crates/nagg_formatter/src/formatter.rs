use std::collections::HashSet;

use nagg_ast::{Comment, Expr, Ranged, TextRange, TextSize};
use nagg_source_file::LineIndex;

use crate::comments::Comments;
use crate::list::last_character;
use crate::options::FormatOptions;
use crate::output::{Output, Snapshot, text_width};

/// What follows a piece of code on the line it ends on.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Suffix {
    pub(crate) width: usize,
    /// Whether the code is directly inside parentheses or brackets that are
    /// already there, so it can be split without adding any.
    pub(crate) is_enclosed: bool,
    /// The brackets around the code, if there are comments in them that need
    /// the code to be split to have a line to go on.
    pub(crate) split: Option<TextRange>,
    /// Whether the chain forms a standalone statement without outer parentheses.
    pub(crate) is_bare_statement: bool,
}

impl Suffix {
    pub(crate) fn of_width(width: usize) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Break lines where needed.
    Expanded,
    /// Write everything on the current line, failing if it goes past `limit`
    /// or if something in it has to be split.
    Flat { limit: usize },
    /// Write everything on the current line, failing only if that is
    /// impossible.
    ForcedFlat,
}

/// The kind of block that has just been written, until something follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterBlock {
    None,
    Match,
    Lambda,
    /// A lambda whose last line belongs to a `match`.
    LambdaEndingInMatch,
}

/// A state to return to when a layout turns out not to fit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Checkpoint {
    output: Snapshot,
    after_block: AfterBlock,
}

pub(crate) struct Formatter<'src> {
    pub(crate) source: &'src str,
    pub(crate) line_index: &'src LineIndex,
    pub(crate) comments: Comments<'src>,
    pub(crate) options: FormatOptions,
    pub(crate) output: Output,
    /// Indentation levels of the current line.
    pub(crate) level: usize,
    /// Indentation levels of the enclosing blocks, outermost first. Levels
    /// that only come from brackets aren't included.
    block_levels: Vec<usize>,
    /// Whether the current statement ends the body of a lambda.
    pub(crate) ends_lambda: bool,
    /// Whether the current expression is a `match` pattern.
    pub(crate) in_pattern: bool,
    after_block: AfterBlock,
    mode: Mode,
    /// Whether the current flat layout is impossible.
    has_failed: bool,
    /// Chains that are known to need one line per segment when they start at a
    /// column and are followed by a suffix of a width.
    pub(crate) split_chains: HashSet<(TextRange, usize, usize)>,
}

impl<'src> Formatter<'src> {
    pub(crate) fn new(
        source: &'src str,
        line_index: &'src LineIndex,
        comments: &'src [Comment],
        options: FormatOptions,
    ) -> Self {
        Self {
            source,
            line_index,
            comments: Comments::new(source, comments, line_index),
            options,
            output: Output::new(source.len(), options.indent.width()),
            level: 0,
            block_levels: vec![0],
            ends_lambda: false,
            in_pattern: false,
            after_block: AfterBlock::None,
            mode: Mode::Expanded,
            has_failed: false,
            split_chains: HashSet::new(),
        }
    }

    pub(crate) fn finish(self) -> String {
        self.output.finish(&self.comments, &self.options)
    }

    pub(crate) fn line(&self, position: TextSize) -> usize {
        self.line_index.line(position)
    }

    pub(crate) fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            output: self.output.snapshot(),
            after_block: self.after_block,
        }
    }

    pub(crate) fn restore(&mut self, checkpoint: Checkpoint) {
        self.output.restore(checkpoint.output);
        self.after_block = checkpoint.after_block;
    }

    // Writing

    pub(crate) fn write(&mut self, text: &str) {
        if self.has_failed {
            return;
        }
        // The body of a `match` only ends with a line that is indented less.
        if self.after_block == AfterBlock::LambdaEndingInMatch {
            self.start_line(self.block_level());
        }
        self.after_block = AfterBlock::None;
        self.output.write(text);
        if let Mode::Flat { limit } = self.mode
            && self.output.column() > limit
        {
            self.has_failed = true;
        }
    }

    /// Writes a token that is at `position` in the source.
    pub(crate) fn token(&mut self, position: TextSize, text: &str) {
        self.write(text);
        if !self.has_failed {
            self.output.mark(position);
        }
    }

    pub(crate) fn source_token(&mut self, range: TextRange) {
        self.token(range.start(), &self.source[range]);
    }

    pub(crate) fn multiline_string(&mut self, range: TextRange) {
        if matches!(self.mode, Mode::Flat { .. }) {
            self.has_failed = true;
        }
        if !self.has_failed {
            self.token(range.start(), "");
            self.output.write_verbatim(&self.source[range]);
            self.token(last_character(range), "");
        }
    }

    // Lines and blocks

    fn start_line(&mut self, level: usize) {
        self.after_block = AfterBlock::None;
        self.output.start_line(level, false);
    }

    pub(crate) fn start_statement(&mut self) {
        self.after_block = AfterBlock::None;
        self.output.start_line(self.level, true);
    }

    /// Starts another line of a statement at the current level.
    ///
    /// Godot only lets the line after the body of a lambda return to the level
    /// of an enclosing block. The levels of brackets don't count.
    pub(crate) fn break_line(&mut self) {
        debug_assert!(!self.is_flat(), "flat code stays on one line");
        let level = match self.after_block {
            AfterBlock::LambdaEndingInMatch => self.block_level(),
            AfterBlock::None | AfterBlock::Match | AfterBlock::Lambda => self.level,
        };
        self.start_line(level);
    }

    /// Whether a line at the current level can directly follow what has been
    /// written, going by the rule for lambdas in [`Formatter::break_line`].
    pub(crate) fn can_break_line(&self) -> bool {
        self.after_block != AfterBlock::Lambda || self.block_levels.contains(&self.level)
    }

    /// Whether the last thing written is the body of a multiline lambda.
    pub(crate) fn is_after_lambda(&self) -> bool {
        matches!(
            self.after_block,
            AfterBlock::Lambda | AfterBlock::LambdaEndingInMatch
        )
    }

    fn block_level(&self) -> usize {
        self.block_levels.last().copied().unwrap_or_default()
    }

    pub(crate) fn indented(&mut self, write_contents: impl FnOnce(&mut Self)) {
        self.level += 1;
        write_contents(self);
        self.level -= 1;
    }

    /// Runs `write_body` one level deeper, at a level that is open as far as
    /// Godot is concerned.
    pub(crate) fn in_block<T>(&mut self, write_body: impl FnOnce(&mut Self) -> T) -> T {
        self.level += 1;
        self.block_levels.push(self.level);
        let result = write_body(self);
        self.block_levels.pop();
        self.level -= 1;
        result
    }

    pub(crate) fn end_match(&mut self) {
        self.after_block = AfterBlock::Match;
    }

    pub(crate) fn end_lambda(&mut self) {
        self.after_block = match self.after_block {
            AfterBlock::Match | AfterBlock::LambdaEndingInMatch => AfterBlock::LambdaEndingInMatch,
            AfterBlock::None | AfterBlock::Lambda => AfterBlock::Lambda,
        };
    }

    // Flat layouts

    pub(crate) fn is_flat(&self) -> bool {
        self.mode != Mode::Expanded
    }

    /// Whether a list with a trailing comma stays on one line.
    pub(crate) fn is_forced_flat(&self) -> bool {
        self.mode == Mode::ForcedFlat
    }

    pub(crate) fn has_failed(&self) -> bool {
        self.has_failed
    }

    pub(crate) fn fail(&mut self) {
        debug_assert!(self.is_flat(), "only flat layouts can fail");
        self.has_failed = true;
    }

    /// Writes `range` on the current line if it fits there together with
    /// `suffix_width` more columns. Leaves the output untouched otherwise.
    pub(crate) fn try_flat(
        &mut self,
        range: TextRange,
        suffix_width: usize,
        write_contents: impl FnOnce(&mut Self),
    ) -> bool {
        match self.options.line_length.checked_sub(suffix_width) {
            Some(limit) => self.try_flat_with_limit(limit, range, write_contents),
            None => false,
        }
    }

    /// Writes `range` on the current line if that doesn't make the line longer
    /// than `limit`.
    pub(crate) fn try_flat_with_limit(
        &mut self,
        limit: usize,
        range: TextRange,
        write_contents: impl FnOnce(&mut Self),
    ) -> bool {
        self.try_mode(Mode::Flat { limit }, range, write_contents)
    }

    /// Writes `range` on the current line even if it is too long, unless there
    /// are comments or statements in it that need a line of their own.
    pub(crate) fn try_forced_flat(
        &mut self,
        range: TextRange,
        write_contents: impl FnOnce(&mut Self),
    ) -> bool {
        self.try_mode(Mode::ForcedFlat, range, write_contents)
    }

    fn try_mode(
        &mut self,
        mode: Mode,
        range: TextRange,
        write_contents: impl FnOnce(&mut Self),
    ) -> bool {
        debug_assert!(!self.is_flat(), "flat layouts don't nest");
        if self.comments.has_own_line_in(range) {
            return false;
        }
        let checkpoint = self.checkpoint();
        self.mode = mode;
        write_contents(self);
        let has_failed = std::mem::take(&mut self.has_failed);
        self.mode = Mode::Expanded;
        if has_failed {
            self.restore(checkpoint);
        }
        !has_failed
    }

    /// Writes an expression on the current line if that is possible at all.
    pub(crate) fn forced_flat(&mut self, expression: &Expr) {
        let range = expression.range();
        if self.is_flat()
            || !self.try_forced_flat(range, |formatter| {
                formatter.expression(expression, Suffix::default());
            })
        {
            self.expression(expression, Suffix::default());
        }
    }

    /// Whether every line from `first_line` on is short enough, with
    /// `suffix_width` more columns on the last one.
    pub(crate) fn lines_fit(&self, first_line: usize, suffix_width: usize) -> bool {
        let last_line = self.output.current_line();
        self.output.line_width(last_line) + suffix_width <= self.options.line_length
            && (first_line..last_line)
                .all(|line| self.output.line_width(line) <= self.options.line_length)
    }

    pub(crate) fn source_width(&self, range: TextRange) -> usize {
        text_width(&self.source[range])
    }
}
