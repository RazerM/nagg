use std::fmt::Write;

use nagg_source_file::LineIndex;
use text_size::TextRange;

/// Appends the line that `range` starts on, with the range underlined.
pub(crate) fn write_snippet(
    source: &str,
    range: TextRange,
    help: Option<&str>,
    output: &mut String,
) {
    const TAB: &str = "    ";

    let line_index = LineIndex::from_source_text(source);
    let line = line_index.line(range.start());
    let line_range = line_index.line_range(line);
    let text = &source[line_range];
    let start = usize::from(range.start() - line_range.start()).min(text.len());
    let end = usize::from(range.end() - line_range.start()).clamp(start, text.len());
    let columns = |text: &str| text.replace('\t', TAB).chars().count();
    let indentation = columns(&text[..start]);
    let width = columns(&text[start..end]).max(1);

    let line_number = line.to_string();
    let gutter = " ".repeat(line_number.len());
    let _ = writeln!(output, " {gutter} |");
    let _ = writeln!(output, " {line_number} | {}", text.replace('\t', TAB));
    let _ = writeln!(
        output,
        " {gutter} | {}{}",
        " ".repeat(indentation),
        "^".repeat(width)
    );
    if let Some(help) = help {
        let _ = writeln!(output, " {gutter} = help: {help}");
    }
}
