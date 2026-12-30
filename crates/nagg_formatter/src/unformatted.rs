//! Code between `# gdformat: off` and `# gdformat: on` comments.

use std::ops::Range;

/// Replaces the formatted lines between the comments with the original ones.
/// The comments in the source and the output are matched by their order.
pub(crate) fn restore_unformatted_regions(source: &str, formatted: String) -> String {
    if !source.contains("gdformat") {
        return formatted;
    }
    let source_lines: Vec<&str> = source.lines().collect();
    let source_regions = find_regions(&source_lines);
    if source_regions.is_empty() {
        return formatted;
    }

    let mut lines: Vec<&str> = formatted.lines().collect();
    let formatted_regions = find_regions(&lines);
    for (source_region, formatted_region) in source_regions.into_iter().zip(formatted_regions).rev()
    {
        lines.splice(
            formatted_region,
            source_lines[source_region].iter().copied(),
        );
    }
    let mut restored = lines.join("\n");
    restored.push('\n');
    restored
}

/// Lines between the comments. A region without an end extends to the end of
/// the script.
fn find_regions(lines: &[&str]) -> Vec<Range<usize>> {
    let mut regions = Vec::new();
    let mut start = None;
    for (index, line) in lines.iter().enumerate() {
        match (directive(line), start) {
            (Some("off"), None) => start = Some(index + 1),
            (Some("on"), Some(region_start)) => {
                regions.push(region_start..index);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(start) = start {
        regions.push(start..lines.len());
    }
    regions
}

/// The state in a line like `# gdformat: off`.
fn directive(line: &str) -> Option<&str> {
    let (name, state) = line.trim().strip_prefix('#')?.split_once(':')?;
    (name.trim() == "gdformat").then_some(state.trim_start())
}
