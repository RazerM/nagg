use std::fmt::Write;
use std::io::stderr;
use std::path::Path;

use nagg_formatter::FormatError;
use nagg_source_file::LineIndex;
use similar::TextDiff;

use super::Outcome;
use crate::files::relative_to_current_directory;
use crate::output::{Location, Problem, has_color};

pub(super) fn write_outcome(
    path: &Path,
    outcome: &Outcome,
    writes_files: bool,
    shows_diff: bool,
    output: &mut String,
) {
    let has_color = has_color(&stderr());
    let path = relative_to_current_directory(path);
    let path = &*path.to_string_lossy();
    match outcome {
        Outcome::Unchanged => {}
        Outcome::Formatted { source, formatted } => {
            let action = if writes_files {
                "reformatted"
            } else {
                "would reformat"
            };
            let _ = writeln!(output, "{action} {path}");
            if shows_diff {
                let diff = TextDiff::from_lines(source.text(), formatted);
                let _ = write!(output, "{}", diff.unified_diff().header(path, path));
            }
        }
        Outcome::Failed { source, error } => match error {
            FormatError::Parse(errors) => {
                let line_index = LineIndex::from_source_text(source.text());
                for error in errors {
                    let problem = Problem {
                        path,
                        name: error.name(),
                        message: &error.to_string(),
                        location: Some(Location {
                            source: source.text(),
                            line_index: &line_index,
                            range: error.range,
                            shows_code: true,
                        }),
                        is_fixable: false,
                        help: error.help(),
                    };
                    problem.write_full(has_color, output);
                }
            }
            _ => {
                let _ = writeln!(output, "{path}: Failed to format, {error}");
            }
        },
        Outcome::Inaccessible(reason) => {
            let _ = writeln!(output, "Cannot open file '{path}': {reason}");
        }
    }
}

/// Scripts that failed to format count as unchanged.
pub(super) fn summary(formatted: usize, total: usize, writes_files: bool) -> String {
    let count = |count: usize| format!("{count} file{}", if count == 1 { "" } else { "s" });
    let unchanged = count(total - formatted);
    let formatted_files = count(formatted);
    if writes_files {
        format!("{formatted_files} reformatted, {unchanged} left unchanged.\n")
    } else if formatted == 0 {
        format!("{unchanged} would be left unchanged.\n")
    } else {
        format!("{formatted_files} would be reformatted, {unchanged} would be left unchanged.\n")
    }
}
