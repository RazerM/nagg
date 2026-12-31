//! Lint rules for GDScript, compatible with gdtoolkit's `gdlint`.
//!
//! [`lint`] parses a script, visits the syntax tree once and calls the
//! enabled rules for each node. Rules that only need the text run on its
//! lines. Every rule lives in a module of its own in [`rules`] and is listed
//! in [`registry`].

mod checker;
mod diagnostic;
mod directives;
mod fix;
mod registry;
mod rules;
pub mod settings;
mod suppressions;

pub use diagnostic::{Diagnostic, DiagnosticKind};
pub use fix::{Edit, Fix, FixResult, lint_and_fix};
pub use registry::{Category, Rule, RuleSelector, RuleSet};
pub use settings::Settings;

use nagg_parser::{ParseError, Parsed};
use nagg_source_file::LineIndex;

use crate::checker::Checker;
use crate::directives::Directives;

/// Lints a script. The text has to use `\n` line endings.
///
/// Diagnostics are sorted by position. A script that doesn't parse only
/// reports its parse errors.
pub fn lint(source: &str, line_index: &LineIndex, settings: &Settings) -> Vec<Diagnostic> {
    let parsed = match nagg_parser::parse(source) {
        Ok(parsed) => parsed,
        Err(errors) => {
            return errors
                .into_iter()
                .map(|error: ParseError| Diagnostic {
                    message: error.to_string(),
                    range: error.range,
                    line: line_index.line(error.range.start()),
                    kind: DiagnosticKind::ParseError(error),
                    fix: None,
                })
                .collect();
        }
    };
    lint_parsed(source, &parsed, line_index, settings)
}

/// Lints an already parsed script.
pub fn lint_parsed(
    source: &str,
    parsed: &Parsed,
    line_index: &LineIndex,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let mut checker = Checker::new(source, &parsed.module, line_index, settings);
    checker.check_module();
    rules::check_lines(&mut checker, parsed);

    let mut diagnostics = suppressions::apply_suppressions(
        checker.into_diagnostics(),
        source,
        parsed,
        line_index,
        settings,
    );
    if !diagnostics.is_empty() {
        let directives = Directives::from_comments(source, &parsed.comments, line_index);
        diagnostics.retain(|diagnostic| {
            !directives.is_suppressed(diagnostic.kind.name(), diagnostic.line)
        });
    }
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.range.start()));
    diagnostics
}
