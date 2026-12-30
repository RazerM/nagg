use text_size::TextRange;

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn max_file_lines(checker: &mut Checker) {
    if !checker.is_enabled(Rule::MaxFileLines) {
        return;
    }
    let maximum = checker.settings.max_file_lines;
    // A final newline ends the last line instead of starting another one.
    let line_count =
        checker.line_index().line_count() - usize::from(checker.source.ends_with('\n'));
    if line_count > maximum {
        let noun = if maximum == 1 { "line" } else { "lines" };
        checker.report(
            Rule::MaxFileLines,
            format!("File has more than {maximum} {noun}"),
            TextRange::empty(checker.line_index().line_start(line_count)),
        );
    }
}
