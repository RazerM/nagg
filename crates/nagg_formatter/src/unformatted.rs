//! Code that comments exclude from formatting, either with
//! `# nagg: ignore[format]` and similar, or between gdtoolkit's
//! `# gdformat: off` and `# gdformat: on`.

use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};

use nagg_ast::TextRange;
use nagg_ast::visitor::string_ranges;
use nagg_parser::{Parsed, parse};
use nagg_source_file::LineIndex;
use nagg_suppression::{
    Action, Header, Suppression, Suppressions, first_header_from_line, header_lines, headers,
    statement_headers,
};

use crate::options::Indent;

const FORMAT: &str = "format";

struct Script<'src> {
    text: &'src str,
    line_index: &'src LineIndex,
    /// Both scripts have the same ones, in different places.
    headers: Vec<Header>,
}

impl<'src> Script<'src> {
    fn new(text: &'src str, parsed: &Parsed, line_index: &'src LineIndex) -> Self {
        Self {
            text,
            line_index,
            headers: headers(&parsed.module, text),
        }
    }

    fn line_text(&self, line: usize) -> &'src str {
        &self.text[self.line_index.line_range(line)]
    }

    fn header_line(&self, index: usize) -> usize {
        self.line_index.line(self.headers[index].range.start())
    }
}

/// What a comment excludes, so that it can be found in the source and in the
/// formatted script.
struct Excluded<'src> {
    headers: Range<usize>,
    /// The comment that starts the region. Blank lines and comments after it
    /// are excluded as well.
    start: Option<&'src str>,
    end: Option<&'src str>,
}

/// Replaces formatted code with the original for `# nagg: ignore[format]` and
/// similar comments. Only the indentation of statements is still formatted, so
/// that they stay in the block they are in.
pub(crate) fn restore_suppressed_code(
    source: &str,
    parsed: &Parsed,
    line_index: &LineIndex,
    formatted: String,
    indent: Indent,
) -> String {
    let suppressions = format_suppressions(source, parsed, line_index);
    if suppressions.is_empty() {
        return formatted;
    }
    if suppressions
        .iter()
        .any(|suppression| suppression.comment.action == Action::FileIgnore)
    {
        return source.to_string();
    }
    // The checks of the output report why it isn't valid.
    let Ok(formatted_parsed) = parse(&formatted) else {
        return formatted;
    };
    let formatted_line_index = LineIndex::from_source_text(&formatted);
    let source_script = Script::new(source, parsed, line_index);
    let formatted_script = Script::new(&formatted, &formatted_parsed, &formatted_line_index);
    if source_script.headers.len() != formatted_script.headers.len() {
        debug_assert!(false, "formatting keeps the statements");
        return source.to_string();
    }

    let mut regions: Vec<(RangeInclusive<usize>, RangeInclusive<usize>)> = suppressions
        .iter()
        .filter_map(|suppression| {
            let mut excluded = excluded(suppression, &source_script)?;
            // The end of a lambda can share a line with the code around it.
            while !(has_whole_lines(&excluded, &source_script)
                && has_whole_lines(&excluded, &formatted_script))
                && let Some(first) =
                    enclosing_statement(&source_script.headers, excluded.headers.start)
            {
                let statement = statement_headers(&source_script.headers, line_index, first);
                let end = excluded.headers.end.max(statement.end);
                excluded.headers = statement.start..end;
            }
            Some((
                excluded_lines(&excluded, &source_script),
                excluded_lines(&excluded, &formatted_script),
            ))
        })
        .collect();
    regions.sort_by_key(|(lines, _)| (*lines.start(), std::cmp::Reverse(*lines.end())));

    let strings = string_ranges(&parsed.module);
    let source_lines =
        indent_like_formatted(&source_script, &formatted_script, &strings, &indent.text());
    let formatted_lines: Vec<&str> = formatted.lines().collect();
    let mut output = String::with_capacity(formatted.len());
    let mut next_source_line = 1;
    let mut next_line = 1;
    for (source_region, region) in regions {
        // Comments can exclude something twice.
        if *source_region.start() < next_source_line || *region.start() < next_line {
            continue;
        }
        push_lines(&mut output, &formatted_lines, next_line..*region.start());
        next_source_line = source_region.end() + 1;
        next_line = region.end() + 1;
        push_lines(
            &mut output,
            &source_lines,
            *source_region.start()..next_source_line,
        );
    }
    push_lines(
        &mut output,
        &formatted_lines,
        next_line..formatted_lines.len() + 1,
    );
    output
}

/// The lines of the source, with statements indented like in the formatted
/// script. The other lines of a statement move along with its first one.
fn indent_like_formatted<'src>(
    source: &Script<'src>,
    formatted: &Script,
    strings: &[TextRange],
    indent: &str,
) -> Vec<Cow<'src, str>> {
    let mut next_header = 0;
    // In the source and in the formatted script, for every statement so far.
    let mut indentations: Vec<(&str, String)> = Vec::new();
    source
        .text
        .lines()
        .enumerate()
        .map(|(index, text)| {
            let line = index + 1;
            if next_header < source.headers.len() && source.header_line(next_header) == line {
                let start = formatted.headers[next_header].range.start();
                let line_start = formatted
                    .line_index
                    .line_start(formatted.header_line(next_header));
                let before = &formatted.text[TextRange::new(line_start, start)];
                let current = indentation(text);
                let wanted = if before.trim().is_empty() {
                    before.to_string()
                } else {
                    // The formatted statement follows a header on its line.
                    let enclosing = indentations.iter().rev().find(|(other, _)| {
                        other.len() < current.len() && current.starts_with(other)
                    });
                    enclosing.map_or_else(String::new, |(_, wanted)| format!("{wanted}{indent}"))
                };
                indentations.push((current, wanted));
                next_header = first_header_from_line(&source.headers, source.line_index, line + 1);
            }

            let start = source.line_index.line_start(line);
            let is_in_string = strings
                .iter()
                .any(|string| string.start() < start && start < string.end());
            if is_in_string || text.trim().is_empty() {
                return Cow::Borrowed(text);
            }
            // Closing brackets can follow the deeper body of a lambda.
            let indentation = indentations
                .iter()
                .rev()
                .find_map(|(current, wanted)| Some((text.strip_prefix(current)?, wanted)));
            match indentation {
                Some((rest, wanted)) => Cow::Owned(format!("{wanted}{rest}")),
                None => Cow::Borrowed(text),
            }
        })
        .collect()
}

fn indentation(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// Appends lines, which are counted from one.
fn push_lines(output: &mut String, lines: &[impl AsRef<str>], range: Range<usize>) {
    for line in range {
        if let Some(line) = lines.get(line - 1) {
            output.push_str(line.as_ref());
            output.push('\n');
        }
    }
}

fn format_suppressions(source: &str, parsed: &Parsed, line_index: &LineIndex) -> Vec<Suppression> {
    let mut suppressions = Suppressions::from_source(source, parsed, line_index).suppressions;
    suppressions.retain(|suppression| {
        suppression
            .comment
            .names
            .iter()
            .any(|name| &source[*name] == FORMAT)
    });
    suppressions
}

fn excluded<'src>(suppression: &Suppression, source: &Script<'src>) -> Option<Excluded<'src>> {
    let Script {
        line_index,
        headers,
        ..
    } = source;
    let line = suppression.comment.line;
    if suppression.comment.action == Action::Disable {
        let first = first_header_from_line(headers, line_index, line);
        let last = first_header_from_line(headers, line_index, suppression.lines.end() + 1);
        return (first < last).then(|| Excluded {
            headers: first..last,
            start: Some(source.line_text(line).trim()),
            end: suppression
                .end
                .as_ref()
                .map(|end| source.line_text(end.line).trim()),
        });
    }

    let next = first_header_from_line(headers, line_index, line);
    let is_above_statement = suppression.comment.is_own_line
        && next < headers.len()
        && source.header_line(next) <= *suppression.lines.end();
    let mut first = if is_above_statement {
        next
    } else {
        // The formatter can't leave out a part of a statement.
        headers
            .iter()
            .position(|header| header_lines(&[*header], line_index).contains(&line))?
    };
    while first > 0
        && (headers[first - 1].is_annotation
            || line_index.line(headers[first - 1].range.end()) == source.header_line(first))
    {
        first -= 1;
    }
    Some(Excluded {
        headers: statement_headers(headers, line_index, first),
        start: None,
        end: None,
    })
}

/// Whether nothing else is on the lines of the excluded statements.
fn has_whole_lines(excluded: &Excluded, script: &Script) -> bool {
    let line_index = script.line_index;
    let headers = &script.headers[excluded.headers.clone()];
    let start = headers[0].range.start();
    let end = headers
        .iter()
        .map(|header| header.range.end())
        .max()
        .unwrap_or(start);
    let before = TextRange::new(line_index.line_start(line_index.line(start)), start);
    let after = TextRange::new(end, line_index.line_range(line_index.line(end)).end());
    let after = script.text[after].trim_start();
    script.text[before].trim().is_empty()
        && (after.is_empty() || after.starts_with('#') || after.starts_with(';'))
}

/// The statement with a lambda that the statement at `index` is in.
fn enclosing_statement(headers: &[Header], index: usize) -> Option<usize> {
    let start = headers[index].range.start();
    headers[..index]
        .iter()
        .rposition(|header| header.range.contains(start) && header.range.start() < start)
}

fn excluded_lines(excluded: &Excluded, script: &Script) -> RangeInclusive<usize> {
    let headers = &script.headers[excluded.headers.clone()];
    let lines = header_lines(headers, script.line_index);
    // Only blank lines and comments can be between a comment and the statements.
    let find_comment = |lines: &mut dyn Iterator<Item = usize>, comment: Option<&str>| {
        lines
            .map(|line| (line, script.line_text(line).trim()))
            .take_while(|(_, text)| text.is_empty() || text.starts_with('#'))
            .find(|(_, text)| Some(*text) == comment)
            .map(|(line, _)| line)
    };
    let start = find_comment(&mut (1..*lines.start()).rev(), excluded.start)
        .map_or(*lines.start(), |line| line + 1);
    let end = find_comment(
        &mut (lines.end() + 1..=script.line_index.line_count()),
        excluded.end,
    )
    .map_or(*lines.end(), |line| line - 1);
    start..=end
}

/// Replaces the formatted lines between the comments with the original ones,
/// except for the indentation of statements. The comments in the source and the
/// output are matched by their order.
pub(crate) fn restore_unformatted_regions(
    source: &str,
    parsed: &Parsed,
    line_index: &LineIndex,
    formatted: String,
    indent: Indent,
) -> String {
    if !source.contains("gdformat") {
        return formatted;
    }
    let source_regions = find_regions(source, parsed, line_index);
    if source_regions.is_empty() {
        return formatted;
    }
    // The checks of the output report why it isn't valid.
    let Ok(formatted_parsed) = parse(&formatted) else {
        return formatted;
    };
    let formatted_line_index = LineIndex::from_source_text(&formatted);
    let formatted_regions = find_regions(&formatted, &formatted_parsed, &formatted_line_index);
    let source_lines = indent_like_formatted(
        &Script::new(source, parsed, line_index),
        &Script::new(&formatted, &formatted_parsed, &formatted_line_index),
        &string_ranges(&parsed.module),
        &indent.text(),
    );
    let formatted_lines: Vec<&str> = formatted.lines().collect();
    let mut output = String::with_capacity(formatted.len());
    let mut next_line = 1;
    for (source_region, region) in source_regions.into_iter().zip(formatted_regions) {
        push_lines(&mut output, &formatted_lines, next_line..region.start);
        push_lines(&mut output, &source_lines, source_region);
        next_line = region.end;
    }
    push_lines(
        &mut output,
        &formatted_lines,
        next_line..formatted_lines.len() + 1,
    );
    output
}

/// Lines between the comments. A region without an end extends to the end of
/// the script.
fn find_regions(text: &str, parsed: &Parsed, line_index: &LineIndex) -> Vec<Range<usize>> {
    let mut regions = Vec::new();
    let mut start = None;
    for comment in parsed.comments.iter().filter(|comment| comment.is_own_line) {
        let line = line_index.line(comment.range.start());
        match (directive(&text[comment.range]), start) {
            (Some("off"), None) => start = Some(line + 1),
            (Some("on"), Some(region_start)) => {
                regions.push(region_start..line);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(start) = start {
        regions.push(start..text.lines().count() + 1);
    }
    regions
}

/// The state in a comment like `# gdformat: off`.
fn directive(comment: &str) -> Option<&str> {
    let (name, state) = comment.trim().strip_prefix('#')?.split_once(':')?;
    (name.trim() == "gdformat").then_some(state.trim_start())
}
