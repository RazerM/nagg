//! Applies comments such as `# nagg: ignore[max-line-length]`, and reports the
//! ones that are wrong or not needed. The rules for that are documented in
//! `docs/rules/invalid-suppression-comment.md` and
//! `docs/rules/unused-suppression-comment.md`.

use nagg_parser::Parsed;
use nagg_source_file::LineIndex;
use nagg_suppression::{Suppression, SuppressionComment, Suppressions};
use text_size::{TextRange, TextSize};

use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::{Edit, Fix, Rule, Settings};

const FORMAT: &str = "format";

/// A name in a comment, and the lines it applies to.
struct Entry<'a> {
    suppression: &'a Suppression,
    /// Index in the names of the comment.
    index: usize,
    rule: Rule,
    is_used: bool,
}

/// Removes the diagnostics that a comment suppresses, and adds the ones about
/// the comments themselves.
pub(crate) fn apply_suppressions(
    mut diagnostics: Vec<Diagnostic>,
    source: &str,
    parsed: &Parsed,
    line_index: &LineIndex,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let Suppressions {
        suppressions,
        errors,
    } = Suppressions::from_source(source, parsed, line_index);
    if suppressions.is_empty() && errors.is_empty() {
        return diagnostics;
    }

    let mut comment_diagnostics = Vec::new();
    let mut report = |rule: Rule, message: String, range: TextRange, fix: Option<Fix>| {
        if settings.is_enabled(rule) {
            comment_diagnostics.push(Diagnostic {
                kind: DiagnosticKind::Rule(rule),
                message,
                range,
                line: line_index.line(range.start()),
                fix,
            });
        }
    };

    for error in errors {
        report(
            Rule::InvalidSuppressionComment,
            error.kind.to_string(),
            error.range,
            None,
        );
    }
    let mut entries = Vec::new();
    for suppression in &suppressions {
        for (index, range) in suppression.comment.names.iter().enumerate() {
            let name = &source[*range];
            if let Some(rule) = Rule::from_name(name) {
                entries.push(Entry {
                    suppression,
                    index,
                    rule,
                    is_used: false,
                });
            } else if name != FORMAT {
                report(
                    Rule::InvalidSuppressionComment,
                    format!("Unknown rule `{name}`"),
                    *range,
                    None,
                );
            }
        }
    }
    diagnostics.retain(|diagnostic| !is_suppressed(diagnostic, &mut entries));

    for suppression in &suppressions {
        let unused: Vec<usize> = entries
            .iter()
            .filter(|entry| std::ptr::eq(entry.suppression, suppression))
            .filter(|entry| !entry.is_used && can_be_unused(entry.rule, settings))
            .map(|entry| entry.index)
            .collect();
        if unused.is_empty() {
            continue;
        }
        let names: Vec<String> = unused
            .iter()
            .map(|index| format!("`{}`", &source[suppression.comment.names[*index]]))
            .collect();
        let list = match names.as_slice() {
            [only] => only.clone(),
            [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
            [] => unreachable!("unused is not empty"),
        };
        report(
            Rule::UnusedSuppressionComment,
            format!("Comment doesn't suppress any {list}"),
            suppression.comment.range,
            Some(remove_names(suppression, &unused, source, line_index)),
        );
    }
    comment_diagnostics.retain(|diagnostic| !is_suppressed(diagnostic, &mut entries));
    diagnostics.append(&mut comment_diagnostics);
    diagnostics
}

fn is_suppressed(diagnostic: &Diagnostic, entries: &mut [Entry]) -> bool {
    let entry = entries.iter_mut().find(|entry| {
        matches!(diagnostic.kind, DiagnosticKind::Rule(rule) if rule == entry.rule)
            && entry.suppression.lines.contains(&diagnostic.line)
    });
    if let Some(entry) = entry {
        entry.is_used = true;
        true
    } else {
        false
    }
}

/// Whether it is certain that a comment isn't needed if nothing was suppressed.
fn can_be_unused(rule: Rule, settings: &Settings) -> bool {
    // The rule could be on in other configs.
    settings.is_enabled(rule)
        && !matches!(
            rule,
            Rule::InvalidSuppressionComment | Rule::UnusedSuppressionComment
        )
}

/// Removes names from a comment and from the `enable` comment that belongs to
/// it, or both comments if no names are left.
fn remove_names(
    suppression: &Suppression,
    names: &[usize],
    source: &str,
    line_index: &LineIndex,
) -> Fix {
    let edits_for = |comment: &SuppressionComment, names: &[usize]| {
        if names.len() == comment.names.len() {
            vec![remove_comment(comment, source, line_index)]
        } else {
            remove_from_list(&comment.names, names)
        }
    };
    let mut edits = edits_for(&suppression.comment, names);
    if let Some(end) = &suppression.end {
        // It can have the names in another order.
        let mut end_names: Vec<usize> = Vec::new();
        for name in names {
            let name = &source[suppression.comment.names[*name]];
            end_names
                .extend((0..end.names.len()).find(|index| {
                    !end_names.contains(index) && &source[end.names[*index]] == name
                }));
        }
        end_names.sort_unstable();
        edits.extend(edits_for(end, &end_names));
    }
    // Comments on the same line share the space between them.
    for index in 1..edits.len() {
        let previous_end = edits[index - 1].range.end();
        let range = edits[index].range;
        if range.start() < previous_end {
            edits[index].range = TextRange::new(previous_end, range.end().max(previous_end));
        }
    }
    Fix::safe(edits)
}

fn remove_from_list(names: &[TextRange], removed: &[usize]) -> Vec<Edit> {
    let first_kept = (0..names.len())
        .find(|index| !removed.contains(index))
        .unwrap_or_default();
    removed
        .iter()
        .map(|index| {
            // Includes the comma before or after the name.
            Edit::delete(if *index < first_kept {
                TextRange::new(names[*index].start(), names[*index + 1].start())
            } else {
                TextRange::new(names[*index - 1].end(), names[*index].end())
            })
        })
        .collect()
}

fn remove_comment(comment: &SuppressionComment, source: &str, line_index: &LineIndex) -> Edit {
    if comment.is_alone {
        return Edit::delete(TextRange::new(
            line_index.line_start(comment.line),
            line_index.line_start(comment.line + 1),
        ));
    }
    let line = line_index.line_range(comment.line);
    let before = &source[TextRange::new(line.start(), comment.range.start())];
    let after = &source[TextRange::new(comment.range.end(), line.end())];
    let range = if before.trim().is_empty() {
        // Another comment follows on the same line.
        let space = after.len() - after.trim_start().len();
        TextRange::new(comment.range.start(), comment.range.end() + size(space))
    } else {
        let space = before.len() - before.trim_end().len();
        TextRange::new(comment.range.start() - size(space), comment.range.end())
    };
    Edit::delete(range)
}

fn size(length: usize) -> TextSize {
    TextSize::try_from(length).expect("source fits in 4 GiB")
}
