use std::collections::HashMap;
use std::fmt::Write;

use md5::{Digest, Md5};
use nagg_linter::DiagnosticKind;
use serde::Serialize;

use super::Outcome;
use crate::files::relative_to_current_directory;
use crate::snippet::write_snippet;

/// Unreadable files and parse errors are always printed; other problems are
/// omitted in GitLab mode.
pub(super) fn write_messages(outcome: &Outcome, is_gitlab: bool, output: &mut String) {
    let path = outcome.path.display();
    let (source, diagnostics) = match &outcome.result {
        Ok(checked) => (checked.source.text(), &checked.diagnostics),
        Err(reason) => {
            let _ = writeln!(output, "Cannot open file '{path}': {reason}");
            return;
        }
    };
    for diagnostic in diagnostics {
        let is_parse_error = matches!(diagnostic.kind, DiagnosticKind::ParseError(_));
        if is_gitlab && !is_parse_error {
            continue;
        }
        let _ = writeln!(
            output,
            "{path}:{}: Error: {} ({})",
            diagnostic.line,
            diagnostic.message,
            diagnostic.kind.name()
        );
        if is_parse_error {
            write_snippet(source, diagnostic.range, diagnostic.kind.help(), output);
        }
    }
}

#[derive(Serialize)]
pub(super) struct GitlabIssue<'a> {
    description: &'a str,
    check_name: &'a str,
    fingerprint: String,
    severity: &'static str,
    location: GitlabLocation,
}

#[derive(Serialize)]
struct GitlabLocation {
    path: String,
    lines: GitlabLines,
}

#[derive(Serialize)]
struct GitlabLines {
    begin: usize,
}

pub(super) fn gitlab_issues(outcomes: &[Outcome]) -> Vec<GitlabIssue<'_>> {
    let mut issues = Vec::new();
    for outcome in outcomes {
        let Ok(checked) = &outcome.result else {
            continue;
        };
        // GitLab expects paths relative to the repository root.
        let path = relative_to_current_directory(&outcome.path)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let mut occurrences: HashMap<String, usize> = HashMap::new();
        for diagnostic in &checked.diagnostics {
            // Line numbers are left out, so that fingerprints stay the same
            // when code moves.
            let name = diagnostic.kind.name();
            let key = format!("{path}:{name}:{}", diagnostic.message);
            let occurrence = occurrences.entry(key.clone()).or_default();
            *occurrence += 1;
            let digest = Md5::digest(format!("{key}:{occurrence}"));
            let mut fingerprint = String::with_capacity(32);
            for byte in digest {
                let _ = write!(fingerprint, "{byte:02x}");
            }
            issues.push(GitlabIssue {
                description: &diagnostic.message,
                check_name: name,
                fingerprint,
                severity: "major",
                location: GitlabLocation {
                    path: path.clone(),
                    lines: GitlabLines {
                        begin: diagnostic.line,
                    },
                },
            });
        }
    }
    issues
}
