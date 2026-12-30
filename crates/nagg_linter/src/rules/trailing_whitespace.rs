use text_size::{TextRange, TextSize};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn trailing_whitespace(checker: &mut Checker) {
    if !checker.is_enabled(Rule::TrailingWhitespace) {
        return;
    }
    for line in 1..=checker.line_index().line_count() {
        let range = checker.line_index().line_range(line);
        let text = &checker.source[range];
        let content = text.trim_end();
        if content.len() < text.len() {
            checker.report(
                Rule::TrailingWhitespace,
                "Trailing whitespace",
                TextRange::new(range.start() + TextSize::of(content), range.end()),
            );
        }
    }
}
