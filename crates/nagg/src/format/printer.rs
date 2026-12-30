use std::fmt::Write;
use std::path::Path;

use nagg_formatter::FormatError;
use nagg_source_file::{LineIndex, SourceFile};
use similar::TextDiff;

use super::Failure;
use crate::files::{link_target, portable_path};
use crate::output::{BOLD, CYAN, GREEN, Location, Problem, RED, display_path, paint};

/// Appends that a script was reformatted, or would be.
pub(super) fn write_formatted(
    path: &Path,
    writes_files: bool,
    has_color: bool,
    output: &mut String,
) {
    let action = if writes_files {
        "Reformatted"
    } else {
        "Would reformat"
    };
    let path = paint(display_path(path), BOLD, has_color);
    let _ = writeln!(output, "{action}: {path}");
}

pub(super) fn write_diff(
    path: &Path,
    source: &SourceFile,
    formatted: &str,
    has_color: bool,
    output: &mut String,
) {
    // A patch can't change the target of a link through the link.
    let target = link_target(path);
    let is_outside = target.is_absolute();
    let path = portable_path(if is_outside { path } else { &target });
    let original = source.original();
    let formatted = source.encode(formatted);
    // A carriage return in a string isn't the end of a line.
    let original: Vec<_> = original.split_inclusive('\n').collect();
    let formatted: Vec<_> = formatted.split_inclusive('\n').collect();
    let diff = TextDiff::configure()
        .newline_terminated(true)
        .diff_slices(&original, &formatted);
    let mut unified_diff = diff.unified_diff();
    unified_diff.header(&path, &path);
    if !has_color {
        let _ = write!(output, "{unified_diff}");
        return;
    }
    for line in unified_diff.to_string().split_inclusive('\n') {
        let style = match line.as_bytes()[0] {
            b'-' => RED,
            b'+' => GREEN,
            b'@' => CYAN,
            _ => {
                output.push_str(line);
                continue;
            }
        };
        let text = line.trim_end_matches(['\r', '\n']);
        output.push_str(&paint(text, style, has_color));
        output.push_str(&line[text.len()..]);
    }
}

pub(super) fn write_failure(path: &Path, failure: &Failure, has_color: bool, output: &mut String) {
    let path = &display_path(path);
    let (name, message) = match failure {
        Failure::Format {
            source,
            error: FormatError::Parse(errors),
        } => {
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
            return;
        }
        Failure::Format { error, .. } => ("format-error", format!("Failed to format: {error}")),
        Failure::Inaccessible(reason) => ("io-error", reason.clone()),
    };
    let problem = Problem {
        path,
        name,
        message: &message,
        location: None,
        is_fixable: false,
        help: None,
    };
    problem.write_full(has_color, output);
}

/// Appends how many scripts there were of each kind, without the ones there
/// are none of.
pub(super) fn write_summary(
    formatted: usize,
    unchanged: usize,
    failed: usize,
    writes_files: bool,
    output: &mut String,
) {
    let counts = [
        (
            formatted,
            if writes_files {
                "reformatted"
            } else {
                "would be reformatted"
            },
        ),
        (
            unchanged,
            if writes_files {
                "left unchanged"
            } else {
                "already formatted"
            },
        ),
        (failed, "failed to format"),
    ];
    let parts: Vec<String> = counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, description)| {
            let noun = if count == 1 { "file" } else { "files" };
            format!("{count} {noun} {description}")
        })
        .collect();
    if !parts.is_empty() {
        let _ = writeln!(output, "{}", parts.join(", "));
    }
}
