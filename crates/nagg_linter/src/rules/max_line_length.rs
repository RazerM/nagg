use crate::Rule;
use crate::checker::Checker;

pub(crate) fn max_line_length(checker: &mut Checker) {
    if !checker.is_enabled(Rule::MaxLineLength) {
        return;
    }
    let maximum = checker.settings.max_line_length;
    let tab_characters = checker.settings.tab_characters;
    for line in 1..=checker.line_index().line_count() {
        let range = checker.line_index().line_range(line);
        let text = &checker.source[range];
        // Every character takes at least one byte, and most lines are short.
        if text.len() * tab_characters.max(1) <= maximum {
            continue;
        }
        let tabs = text.bytes().filter(|byte| *byte == b'\t').count();
        let length = text.chars().count() - tabs + tabs * tab_characters;
        if length > maximum {
            let noun = if maximum == 1 {
                "character"
            } else {
                "characters"
            };
            checker.report(
                Rule::MaxLineLength,
                format!("Line is longer than {maximum} {noun}"),
                range,
            );
        }
    }
}
