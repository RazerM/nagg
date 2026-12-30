use text_size::{TextRange, TextSize};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

pub(crate) fn trailing_whitespace(checker: &mut Checker) {
    if !checker.is_enabled(Rule::TrailingWhitespace) {
        return;
    }
    for line in 1..=checker.line_index().line_count() {
        let range = checker.line_index().line_range(line);
        let text = &checker.source[range];
        let content = text.trim_end();
        if content.len() < text.len() {
            let whitespace = TextRange::new(range.start() + TextSize::of(content), range.end());
            let fix = (!checker.is_in_string(range.end())).then(|| Fix {
                edits: vec![Edit::delete(whitespace)],
            });
            checker.report_with_fix(
                Rule::TrailingWhitespace,
                "Trailing whitespace",
                whitespace,
                fix,
            );
        }
    }
}
