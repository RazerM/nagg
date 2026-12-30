use text_size::{TextRange, TextSize};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn mixed_tabs_and_spaces(checker: &mut Checker) {
    if !checker.is_enabled(Rule::MixedTabsAndSpaces) {
        return;
    }
    for line in 1..=checker.line_index().line_count() {
        let range = checker.line_index().line_range(line);
        let text = &checker.source[range];
        let indentation = &text[..text.len() - text.trim_start_matches(['\t', ' ']).len()];
        if !(indentation.contains('\t') && indentation.contains(' ')) {
            continue;
        }
        let start = range.start();
        if checker.is_in_string(start) {
            continue;
        }
        checker.report(
            Rule::MixedTabsAndSpaces,
            "Mixed tabs and spaces",
            TextRange::at(start, TextSize::of(indentation)),
        );
    }
}
