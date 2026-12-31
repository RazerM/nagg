use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use md5::{Digest, Md5};
use nagg_linter::{Applicability, Diagnostic, DiagnosticKind, Rule};
use nagg_source_file::LineIndex;
use serde::Serialize;

use super::{Mode, Outcome, OutputFormat};
use crate::files::portable_path;
use crate::output::{GREEN, Location, Problem, RED, display_path, fixable_marker, paint};

pub(super) struct Printer {
    pub(super) format: OutputFormat,
    pub(super) has_color: bool,
    pub(super) mode: Mode,
}

#[derive(Clone, Copy)]
pub(super) struct Counts {
    pub(super) problems: usize,
    pub(super) fixed: usize,
    pub(super) ignored: usize,
    pub(super) fixable: usize,
    pub(super) unsafely_fixable: usize,
}

impl Printer {
    /// Unreadable files and parse errors are always printed; other problems are
    /// omitted in GitLab mode.
    pub(super) fn render_problems(&self, outcome: &Outcome) -> String {
        let mut output = String::new();
        if matches!(&outcome.result, Ok(checked) if checked.diagnostics.is_empty()) {
            return output;
        }
        let path = &if self.format == OutputFormat::Github {
            portable_path(&outcome.path)
        } else {
            display_path(&outcome.path)
        };
        let checked = match &outcome.result {
            Ok(checked) => checked,
            Err(reason) => {
                let problem = Problem {
                    path,
                    name: "io-error",
                    message: reason,
                    location: None,
                    is_fixable: false,
                    help: None,
                };
                self.write_problem(&problem, &mut output);
                return output;
            }
        };
        let source = checked.text.as_str();
        let line_index = LineIndex::from_source_text(source);
        for diagnostic in &checked.diagnostics {
            let is_parse_error = matches!(diagnostic.kind, DiagnosticKind::ParseError(_));
            if self.format == OutputFormat::Gitlab && !is_parse_error {
                continue;
            }
            let problem = Problem {
                path,
                name: diagnostic.kind.name(),
                message: &diagnostic.message,
                location: Some(Location {
                    source,
                    line_index: &line_index,
                    range: diagnostic.range,
                    shows_code: is_parse_error || !diagnostic.range.is_empty(),
                }),
                is_fixable: self.is_fixable(diagnostic),
                help: diagnostic.kind.help(),
            };
            self.write_problem(&problem, &mut output);
        }
        output
    }

    fn write_problem(&self, problem: &Problem, output: &mut String) {
        match self.format {
            OutputFormat::Concise => problem.write_concise(self.has_color, output),
            OutputFormat::Github => problem.write_github(output),
            OutputFormat::Full | OutputFormat::Gitlab => {
                problem.write_full(self.has_color, output);
            }
        }
    }

    pub(super) fn render_statistics(&self, outcomes: &[Outcome]) -> String {
        let mut counts: BTreeMap<&str, (usize, bool)> = BTreeMap::new();
        for outcome in outcomes {
            match &outcome.result {
                Ok(checked) => {
                    for diagnostic in &checked.diagnostics {
                        let (count, is_fixable) = counts.entry(diagnostic.kind.name()).or_default();
                        *count += 1;
                        *is_fixable |= self.is_fixable(diagnostic);
                    }
                }
                Err(_) => counts.entry("io-error").or_default().0 += 1,
            }
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
        let width = counts
            .first()
            .map_or(0, |(_, (count, _))| count.to_string().len());
        let mut output = String::new();
        for (name, (count, is_fixable)) in counts {
            let name = paint(name, RED.bold(), self.has_color);
            let _ = write!(output, "{count:>width$} {name}");
            if is_fixable {
                let _ = write!(output, " {}", fixable_marker(self.has_color));
            }
            output.push('\n');
        }
        if !output.is_empty() {
            output.push('\n');
        }
        output
    }

    fn is_fixable(&self, diagnostic: &Diagnostic) -> bool {
        self.mode == Mode::Check
            && matches!(&diagnostic.fix, Some(fix) if fix.applicability == Applicability::Safe)
    }

    pub(super) fn write_summary(&self, counts: Counts, output: &mut String) {
        let Counts {
            problems,
            fixed,
            ignored,
            fixable,
            unsafely_fixable,
        } = counts;
        if self.mode == Mode::AddIgnores && ignored > 0 {
            let noun = if ignored == 1 { "problem" } else { "problems" };
            let _ = writeln!(output, "Suppressed {ignored} {noun} with comments.");
            if problems == 0 {
                return;
            }
        }
        let total = problems + fixed;
        let noun = if total == 1 { "problem" } else { "problems" };
        let _ = if fixed > 0 {
            writeln!(
                output,
                "Found {total} {noun} ({fixed} fixed, {problems} remaining)."
            )
        } else if problems > 0 {
            writeln!(output, "Found {total} {noun}.")
        } else {
            let message = paint("All checks passed!", GREEN.bold(), self.has_color);
            writeln!(output, "{message}")
        };
        if self.mode == Mode::Check && fixable > 0 {
            let marker = fixable_marker(self.has_color);
            let _ = writeln!(
                output,
                "{marker} {fixable} fixable with the `--fix` option."
            );
        }
        if self.mode != Mode::Fix(Applicability::Unsafe) && unsafely_fixable > 0 {
            let _ = writeln!(
                output,
                "{unsafely_fixable} fixable with `--fix --unsafe-fixes` (may change script behaviour)."
            );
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
        let path = portable_path(&outcome.path);
        let mut occurrences: HashMap<String, usize> = HashMap::new();
        for diagnostic in &checked.diagnostics {
            // Line numbers are left out, so that fingerprints stay the same
            // when code moves.
            let name = diagnostic.kind.name();
            let message = match diagnostic.message.rsplit_once(" on line ") {
                Some((message, _)) if name == Rule::DuplicatedName.name() => message,
                _ => &diagnostic.message,
            };
            let key = format!("{path}:{name}:{message}");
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
