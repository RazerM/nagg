use std::fmt::Write;
use std::path::Path;

use nagg_formatter::FormatError;
use nagg_source_file::LineIndex;
use similar::TextDiff;

use super::Outcome;
use crate::snippet::write_snippet;

pub(super) fn write_outcome(
    path: &Path,
    outcome: &Outcome,
    writes_files: bool,
    shows_diff: bool,
    output: &mut String,
) {
    let path = path.display();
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
                let path = path.to_string();
                let diff = TextDiff::from_lines(source.text(), formatted);
                let _ = write!(output, "{}", diff.unified_diff().header(&path, &path));
            }
        }
        Outcome::Failed { source, error } => match error {
            FormatError::Parse(errors) => {
                let line_index = LineIndex::from_source_text(source.text());
                for error in errors {
                    let line = line_index.line(error.range.start());
                    let _ = writeln!(output, "{path}:{line}: Error: {error} ({})", error.name());
                    write_snippet(source.text(), error.range, error.help(), output);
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
