//! Code that comments exclude from formatting, either with
//! `# nagg: ignore[format]` and similar, or between gdtoolkit's
//! `# gdformat: off` and `# gdformat: on`.

use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};

use nagg_ast::visitor::string_ranges;
use nagg_ast::{TextRange, TextSize};
use nagg_parser::{Parsed, parse};
use nagg_source_file::LineIndex;
use nagg_suppression::{
    Action, Header, Suppression, Suppressions, first_header_from_line, header_lines, headers,
    statement_headers,
};

use crate::options::Indent;

const FORMAT: &str = "format";

/// Warnings about the header of a function, never its body.
const FUNCTION_WARNINGS: [&str; 2] = ["native_method_override", "unused_parameter"];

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
/// similar comments, and for lines that can't be split. Only the indentation of
/// statements is still formatted, so that they stay in the block they are in.
pub(crate) fn restore_suppressed_code(
    source: &str,
    parsed: &Parsed,
    line_index: &LineIndex,
    formatted: String,
    indent: Indent,
) -> String {
    let suppressions = format_suppressions(source, parsed, line_index);
    let unsplittable = unsplittable_statements(source, parsed, line_index);
    if suppressions.is_empty() && unsplittable.is_empty() {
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
        .filter_map(|suppression| excluded(suppression, &source_script))
        .chain(
            unsplittable
                .iter()
                .map(|first| excluded_statement(*first, &source_script)),
        )
        .map(|mut excluded| {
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
            (
                excluded_lines(&excluded, &source_script),
                excluded_lines(&excluded, &formatted_script),
            )
        })
        .collect();
    regions.sort_by_key(|(lines, _)| *lines.start());
    regions.dedup_by(|(next_source, next), (source, formatted)| {
        let overlaps = next_source.start() <= source.end() || next.start() <= formatted.end();
        if overlaps {
            *source = *source.start()..=*source.end().max(next_source.end());
            *formatted = *formatted.start()..=*formatted.end().max(next.end());
        }
        overlaps
    });

    let strings = string_ranges(&parsed.module);
    let source_regions: Vec<_> = regions
        .iter()
        .map(|(lines, _)| *lines.start()..lines.end() + 1)
        .collect();
    let source_lines = indent_like_formatted(
        &source_script,
        &formatted_script,
        &source_regions,
        &strings,
        &indent.text(),
    );
    let formatted_lines: Vec<&str> = formatted.lines().collect();
    let mut output = String::with_capacity(formatted.len());
    let mut next_line = 1;
    for (source_region, region) in regions {
        push_lines(&mut output, &formatted_lines, next_line..*region.start());
        next_line = region.end() + 1;
        push_lines(
            &mut output,
            &source_lines,
            *source_region.start()..source_region.end() + 1,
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
/// script. The other lines of a statement, including lambdas in it, move along
/// with its first one.
fn indent_like_formatted<'src>(
    source: &Script<'src>,
    formatted: &Script,
    regions: &[Range<usize>],
    strings: &[TextRange],
    indent: &str,
) -> Vec<Cow<'src, str>> {
    let mut next_header = 0;
    let mut next_string = 0;
    let mut next_region = 0;
    // The end of the last statement that is entirely in a region. The ones that
    // start before it are in a lambda.
    let mut statement_end = TextSize::default();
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
                let enclosing = indentations
                    .iter()
                    .rev()
                    .find(|(other, _)| other.len() < current.len() && current.starts_with(other));
                let is_in_lambda = source.headers[next_header].range.start() < statement_end;
                let wanted = if is_in_lambda && let Some((other, wanted)) = enclosing {
                    let deeper = &current[other.len()..];
                    // Godot rejects tabs mixed with spaces.
                    let is_mixed = deeper
                        .bytes()
                        .any(|byte| !indent.as_bytes().contains(&byte));
                    format!("{wanted}{}", if is_mixed { indent } else { deeper })
                } else if before.trim().is_empty() {
                    before.to_string()
                } else {
                    // The formatted statement follows a header on its line.
                    enclosing.map_or_else(String::new, |(_, wanted)| format!("{wanted}{indent}"))
                };
                indentations.push((current, wanted));

                let first = next_header;
                next_header = first_header_from_line(&source.headers, source.line_index, line + 1);
                while regions
                    .get(next_region)
                    .is_some_and(|lines| lines.end <= line)
                {
                    next_region += 1;
                }
                if let Some(region) = regions
                    .get(next_region)
                    .filter(|region| region.contains(&line))
                {
                    statement_end = source.headers[first..next_header]
                        .iter()
                        .map(|header| header.range.end())
                        .filter(|end| source.line_index.line(*end) < region.end)
                        .fold(statement_end, TextSize::max);
                }
            }

            let start = source.line_index.line_start(line);
            while strings
                .get(next_string)
                .is_some_and(|string| string.end() <= start)
            {
                next_string += 1;
            }
            let is_in_string = strings
                .get(next_string)
                .is_some_and(|string| string.start() < start);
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

/// The statements that can't be split into several lines, because an annotation
/// or comment would then apply to only one of them.
fn unsplittable_statements(source: &str, parsed: &Parsed, line_index: &LineIndex) -> Vec<usize> {
    let has_any = |texts: &[&str]| {
        texts
            .iter()
            .any(|text| memchr::memmem::find(source.as_bytes(), text.as_bytes()).is_some())
    };
    if !has_any(&["@warning_ignore", "##", "nagg:", "gdlint:"]) {
        return Vec::new();
    }
    let headers = headers(&parsed.module, source);
    let is_suppression = |comment: &str| comment.contains("nagg:") || comment.contains("gdlint:");
    // Whether a comment in the brackets of a statement applies to a line with
    // several elements.
    let has_comment_for_elements = |index: usize| {
        let header: &Header = &headers[index];
        let first = parsed
            .comments
            .partition_point(|comment| comment.range.start() < header.range.start());
        parsed.comments[first..]
            .iter()
            .take_while(|comment| comment.range.start() < header.range.end())
            .filter(|comment| !comment.is_own_line && is_suppression(&source[comment.range]))
            .any(|comment| {
                let start = comment.range.start();
                let is_in_lambda = headers
                    .get(index + 1)
                    .is_some_and(|next| next.range.start() < start);
                let line_start = line_index.line_start(line_index.line(start));
                let line = TextRange::new(line_start.max(header.range.start()), start);
                !is_in_lambda && has_several_elements(&source[line])
            })
    };
    let mut statements = Vec::new();
    for (index, header) in headers.iter().enumerate() {
        let line = line_index.line(header.range.end());
        // Lambdas and superclasses are in the header of their statement.
        let next = headers[index + 1..]
            .iter()
            .find(|next| next.range.start() >= header.range.end());
        let has_next = next.is_some_and(|next| line_index.line(next.range.start()) == line);
        if header.is_annotation {
            continue;
        }
        let text = &source[header.range];
        let is_function = text.starts_with("func") || text.starts_with("static func");
        let is_class = text.starts_with("class ");
        let annotation_count = headers[..index]
            .iter()
            .rev()
            .take_while(|annotation| annotation.is_annotation)
            .count();
        let first = index - annotation_count;
        let has_warning = headers[first..index]
            .iter()
            .map(|annotation| &source[annotation.range])
            .filter(|annotation| annotation.starts_with("@warning_ignore"))
            .any(|annotation| {
                // An argument can also be a constant.
                let arguments = annotation.split(['(', ')', ',']).skip(1);
                let mut warnings = arguments
                    .map(|argument| argument.trim().trim_matches(['"', '\'']))
                    .filter(|argument| !argument.is_empty());
                !(is_function && warnings.all(|warning| FUNCTION_WARNINGS.contains(&warning)))
            });

        let start = headers[first].range.start();
        let next_comment = parsed
            .comments
            .partition_point(|comment| comment.range.start() < start);
        let mut above_end = start;
        let comment_above = parsed.comments[..next_comment]
            .iter()
            .rev()
            .take_while(|comment| {
                let between = TextRange::new(comment.range.end(), above_end);
                above_end = comment.range.start();
                comment.is_own_line && source[between].trim().is_empty()
            })
            .map(|comment| &source[comment.range])
            .find(|text| is_suppression(text) && text.contains("ignore"));
        // gdlint's comments only apply to the next line. Functions don't stay
        // on the line of their annotations, except for `@abstract`.
        let has_comment_above_annotation = is_function
            && comment_above.is_some_and(|text| text.contains("gdlint:"))
            && headers[first..index].iter().any(|annotation| {
                line_index.line(annotation.range.end()) == line_index.line(header.range.start())
                    && &source[annotation.range] != "@abstract"
            });
        let line_end = line_index.line_range(line).end();
        let has_comment = parsed.comments[next_comment..]
            .iter()
            .take_while(|comment| comment.range.start() < line_end)
            .last()
            .filter(|comment| line_index.line(comment.range.start()) == line)
            .is_some_and(|comment| {
                let text = &source[comment.range];
                is_suppression(text) || ((is_function || is_class) && text.starts_with("##"))
            });
        if has_next && (has_warning || has_comment || comment_above.is_some())
            || has_comment_above_annotation
            || has_comment_for_elements(index)
        {
            statements.push(index);
        }
    }
    statements
}

/// Whether a line in brackets has a comma between elements. Commas in nested
/// brackets don't count.
fn has_several_elements(line: &str) -> bool {
    let line = line.trim_end();
    let mut depth = 0;
    line.strip_suffix(',')
        .unwrap_or(line)
        .bytes()
        .rev()
        .any(|byte| {
            match byte {
                b')' | b']' | b'}' => depth += 1,
                b'(' | b'[' | b'{' => depth -= 1,
                _ => {}
            }
            byte == b',' && depth <= 0
        })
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
        let enclosing = headers.iter().rposition(|header| {
            let lines = header_lines(&[*header], line_index);
            *lines.start() < line && line <= *lines.end()
        });
        if let Some(enclosing) = enclosing
            && !(first < last && headers[first].range.start() < headers[enclosing].range.end())
        {
            let mut excluded = excluded_statement(enclosing, source);
            excluded.headers.end = excluded.headers.end.max(last);
            return Some(excluded);
        }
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
    let first = if is_above_statement {
        next
    } else {
        headers
            .iter()
            .position(|header| header_lines(&[*header], line_index).contains(&line))?
    };
    Some(excluded_statement(first, source))
}

/// Excludes a whole statement with everything else on its lines, because the
/// formatter can't leave out a part of it.
fn excluded_statement<'src>(mut first: usize, source: &Script<'src>) -> Excluded<'src> {
    let Script {
        line_index,
        headers,
        ..
    } = source;
    while first > 0
        && (headers[first - 1].is_annotation
            || line_index.line(headers[first - 1].range.end()) == source.header_line(first))
    {
        first -= 1;
    }
    Excluded {
        headers: statement_headers(headers, line_index, first),
        start: None,
        end: None,
    }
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
        &source_regions,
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
