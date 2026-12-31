//! Lint rules for GDScript, compatible with gdtoolkit's `gdlint`.
//!
//! [`lint`] runs the enabled rules on the syntax tree and source lines.
//! Rules are implemented in [`rules`] and listed in [`registry`].

mod add_ignores;
mod checker;
mod diagnostic;
mod directives;
mod fix;
mod registry;
mod rules;
pub mod settings;
mod suppressions;

pub use add_ignores::{IgnoreResult, add_ignores};
pub use diagnostic::{Diagnostic, DiagnosticKind};
pub use fix::{Applicability, Edit, Fix, FixResult, lint_and_fix};
pub use registry::{Category, Rule, RuleSelector, RuleSet};
pub use settings::Settings;

use std::path::Path;

use nagg_parser::{ParseError, Parsed};
use nagg_source_file::LineIndex;

use crate::checker::Checker;
use crate::directives::Directives;

/// Lints a script. The text has to use `\n` line endings.
///
/// Diagnostics are sorted by position. A script that doesn't parse only
/// reports its parse errors.
///
/// Pass the script's `path` to check relative and `res://` paths in `preload` calls.
pub fn lint(
    source: &str,
    path: Option<&Path>,
    line_index: &LineIndex,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let parsed = match nagg_parser::parse(source) {
        Ok(parsed) => parsed,
        Err(errors) => return parse_error_diagnostics(errors, line_index),
    };
    lint_parsed(source, path, &parsed, line_index, settings)
}

fn parse_error_diagnostics(errors: Vec<ParseError>, line_index: &LineIndex) -> Vec<Diagnostic> {
    errors
        .into_iter()
        .map(|error| Diagnostic {
            message: error.to_string(),
            range: error.range,
            line: line_index.line(error.range.start()),
            kind: DiagnosticKind::ParseError(error),
            fix: None,
        })
        .collect()
}

/// Lints an already parsed script.
pub fn lint_parsed(
    source: &str,
    path: Option<&Path>,
    parsed: &Parsed,
    line_index: &LineIndex,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let mut checker = Checker::new(source, path, &parsed.module, line_index, settings);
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
