use std::borrow::Cow;
use std::path::Path;

use nagg_source_file::LineIndex;
use text_size::{TextRange, TextSize};

use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::{Settings, lint};

/// Maximum number of fix passes, since one fix (such as nested `else` branches)
/// can unlock another.
const MAX_PASSES: usize = 100;

/// Replaces the text in `range` with `content`.
#[derive(Clone, Debug)]
pub struct Edit {
    pub range: TextRange,
    pub content: Cow<'static, str>,
}

impl Edit {
    pub(crate) fn delete(range: TextRange) -> Self {
        Self {
            range,
            content: Cow::Borrowed(""),
        }
    }

    pub(crate) fn replace(range: TextRange, content: impl Into<Cow<'static, str>>) -> Self {
        Self {
            range,
            content: content.into(),
        }
    }

    pub(crate) fn insert(position: TextSize, content: &'static str) -> Self {
        Self::replace(TextRange::empty(position), content)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Applicability {
    /// The fix may change the script's behaviour.
    Unsafe,
    Safe,
}

/// Edits in source order that belong together.
#[derive(Clone, Debug)]
pub struct Fix {
    pub edits: Vec<Edit>,
    pub applicability: Applicability,
}

impl Fix {
    pub(crate) fn safe(edits: Vec<Edit>) -> Self {
        Self {
            edits,
            applicability: Applicability::Safe,
        }
    }

    pub(crate) fn unsafe_to_apply(edits: Vec<Edit>) -> Self {
        Self {
            edits,
            applicability: Applicability::Unsafe,
        }
    }

    fn range(&self) -> Option<TextRange> {
        let first = self.edits.first()?;
        let last = self.edits.last()?;
        Some(first.range.cover(last.range))
    }
}

#[derive(Clone, Debug)]
pub struct FixResult {
    pub text: String,
    pub fixed_count: usize,
    /// The problems that are left in `text`.
    pub diagnostics: Vec<Diagnostic>,
}

/// Lints a script and applies safe fixes. Pass [`Applicability::Unsafe`] to
/// include fixes that may change the script's behaviour.
///
/// The input must use `\n` line endings. If a batch of fixes introduces a
/// parse error, the entire batch is discarded.
pub fn lint_and_fix(
    source: &str,
    path: Option<&Path>,
    settings: &Settings,
    applicability: Applicability,
) -> FixResult {
    let lint_text = |text: &str| lint(text, path, &LineIndex::from_source_text(text), settings);
    let mut result = FixResult {
        text: source.to_string(),
        fixed_count: 0,
        diagnostics: lint_text(source),
    };
    for _ in 0..MAX_PASSES {
        let (text, count) = apply_fixes(&result.text, &result.diagnostics, applicability);
        if count == 0 {
            break;
        }
        let diagnostics = lint_text(&text);
        if diagnostics
            .iter()
            .any(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::ParseError(_)))
        {
            break;
        }
        result = FixResult {
            text,
            fixed_count: result.fixed_count + count,
            diagnostics,
        };
    }
    result
}

/// Applies the fixes that don't overlap, and returns how many there were.
fn apply_fixes(
    source: &str,
    diagnostics: &[Diagnostic],
    applicability: Applicability,
) -> (String, usize) {
    let mut fixes: Vec<(TextRange, &Fix)> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic.fix.as_ref())
        .filter(|fix| fix.applicability >= applicability)
        .filter_map(|fix| Some((fix.range()?, fix)))
        .collect();
    fixes.sort_by_key(|(range, _)| (range.start(), range.end()));

    let mut text = String::with_capacity(source.len());
    let mut position = TextSize::new(0);
    let mut count = 0;
    for (range, fix) in fixes {
        if range.start() < position {
            continue;
        }
        for edit in &fix.edits {
            text.push_str(&source[TextRange::new(position, edit.range.start())]);
            text.push_str(&edit.content);
            position = edit.range.end();
        }
        count += 1;
    }
    text.push_str(&source[usize::from(position)..]);
    (text, count)
}
