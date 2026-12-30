use text_size::TextRange;

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn inconsistent_indentation(checker: &mut Checker, indentation: &[TextRange]) {
    if !checker.is_enabled(Rule::InconsistentIndentation) {
        return;
    }
    for range in indentation {
        let message = if checker.source[*range].starts_with('\t') {
            "Indented with tabs, but the first indented line uses spaces"
        } else {
            "Indented with spaces, but the first indented line uses tabs"
        };
        checker.report(Rule::InconsistentIndentation, message, *range);
    }
}
