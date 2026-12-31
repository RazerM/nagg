use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;
use std::path::Path;

use nagg_ast::Comment;
use nagg_ast::comparable::ComparableModule;
use nagg_ast::visitor::string_ranges;
use nagg_parser::Parsed;
use nagg_source_file::LineIndex;
use nagg_suppression::{
    Action, Header, Suppression, Suppressions, header_lines, headers, last_ignored_line,
};
use text_size::{TextRange, TextSize};

use crate::checker::is_in_string;
use crate::{Diagnostic, DiagnosticKind, Rule, Settings, lint_parsed};

/// Adding a comment can trigger `max-line-length` on the next pass.
const MAX_PASSES: usize = 3;

#[derive(Clone, Debug)]
pub struct IgnoreResult {
    pub text: String,
    pub ignored_count: usize,
    /// Problems that remain after adding comments.
    pub diagnostics: Vec<Diagnostic>,
}

/// Adds or extends ignore comments for the enabled rules. The input must use
/// `\n` line endings.
pub fn add_ignores(source: &str, path: Option<&Path>, settings: &Settings) -> IgnoreResult {
    let line_index = LineIndex::from_source_text(source);
    let parsed = match nagg_parser::parse(source) {
        Ok(parsed) => parsed,
        Err(errors) => {
            return IgnoreResult {
                text: source.to_string(),
                ignored_count: 0,
                diagnostics: crate::parse_error_diagnostics(errors, &line_index),
            };
        }
    };
    let module = ComparableModule::new(&parsed.module, source);
    let mut diagnostics = lint_parsed(source, path, &parsed, &line_index, settings);
    let problem_count = diagnostics.len();
    let mut text = source.to_string();
    let mut comments = Comments::new(source, &parsed, &line_index);
    for _ in 0..MAX_PASSES {
        if !comments.add(&diagnostics) {
            break;
        }
        let new_text = comments.insert();
        let Ok(new_parsed) = nagg_parser::parse(&new_text) else {
            break;
        };
        if ComparableModule::new(&new_parsed.module, &new_text) != module {
            break;
        }
        let new_line_index = LineIndex::from_source_text(&new_text);
        diagnostics = lint_parsed(&new_text, path, &new_parsed, &new_line_index, settings);
        text = new_text;
    }
    IgnoreResult {
        text,
        ignored_count: problem_count.saturating_sub(diagnostics.len()),
        diagnostics,
    }
}

/// Plan all insertions relative to the original source, even on later passes.
struct Comments<'a> {
    source: &'a str,
    line_index: &'a LineIndex,
    suppressions: Vec<Suppression>,
    strings: Vec<TextRange>,
    headers: Vec<Header>,
    header_lines: Vec<RangeInclusive<usize>>,
    /// Lines with only a comment.
    comment_lines: HashSet<usize>,
    /// Lines that end in a documentation comment.
    documented_lines: HashSet<usize>,
    file_rules: Vec<Rule>,
    above: BTreeMap<usize, Vec<Rule>>,
    trailing: BTreeMap<usize, Vec<Rule>>,
    /// Rules to append to existing comments, keyed by insertion offset.
    extended: BTreeMap<TextSize, Vec<Rule>>,
}

impl<'a> Comments<'a> {
    fn new(source: &'a str, parsed: &Parsed, line_index: &'a LineIndex) -> Self {
        let headers = headers(&parsed.module, source);
        let comment_lines = |is_wanted: fn(&Comment, &str) -> bool| {
            parsed
                .comments
                .iter()
                .filter(|comment| is_wanted(comment, source))
                .map(|comment| line_index.line(comment.range.start()))
                .collect()
        };
        Self {
            source,
            line_index,
            suppressions: Suppressions::from_source(source, parsed, line_index).suppressions,
            strings: string_ranges(&parsed.module),
            header_lines: headers
                .iter()
                .map(|header| header_lines(std::slice::from_ref(header), line_index))
                .collect(),
            headers,
            comment_lines: comment_lines(|comment, _| comment.is_own_line),
            documented_lines: comment_lines(|comment, source| {
                !comment.is_own_line && source[comment.range].starts_with("##")
            }),
            file_rules: Vec::new(),
            above: BTreeMap::new(),
            trailing: BTreeMap::new(),
            extended: BTreeMap::new(),
        }
    }

    /// Returns true if this pass added any rules to the plan.
    fn add(&mut self, diagnostics: &[Diagnostic]) -> bool {
        let lines: Vec<usize> = diagnostics
            .iter()
            .map(|diagnostic| self.original_line(diagnostic.line))
            .collect();
        let mut has_changed = false;
        for (diagnostic, line) in diagnostics.iter().zip(lines) {
            let DiagnosticKind::Rule(rule) = diagnostic.kind else {
                continue;
            };
            let rules = match rule {
                // The comments themselves are the problem.
                Rule::InvalidSuppressionComment | Rule::UnusedSuppressionComment => continue,
                // Problems with the whole script have no range.
                _ if diagnostic.range.is_empty() => &mut self.file_rules,
                _ => {
                    if let Some(end) = self.end_of_names(line) {
                        self.extended.entry(end).or_default()
                    } else if self.needs_comment_above(line) {
                        self.above.entry(self.comment_start(line)).or_default()
                    } else if let Some(line) = self.trailing_comment_line(line) {
                        self.trailing.entry(line).or_default()
                    } else {
                        continue;
                    }
                }
            };
            if !rules.contains(&rule) {
                rules.push(rule);
                has_changed = true;
            }
        }
        self.remove_covered_rules();
        has_changed
    }

    /// Maps a diagnostic in the edited script back to its original line.
    fn original_line(&self, line: usize) -> usize {
        let line = line
            .saturating_sub(usize::from(!self.file_rules.is_empty()))
            .max(1);
        let comment_count = self
            .above
            .keys()
            .enumerate()
            .take_while(|(index, commented_line)| line > *commented_line + index)
            .count();
        line - comment_count
    }

    /// The end of the last name in an `ignore` comment that applies to `line`.
    fn end_of_names(&self, line: usize) -> Option<TextSize> {
        self.suppressions
            .iter()
            .filter(|suppression| {
                suppression.comment.action == Action::Ignore && suppression.lines.contains(&line)
            })
            .find_map(|suppression| suppression.comment.names.last())
            .map(|name| name.end())
    }

    /// Keep ignore directives separate from documentation and standalone comments.
    fn needs_comment_above(&self, line: usize) -> bool {
        let is_blank = self.source[self.line_index.line_range(line)]
            .trim()
            .is_empty();
        self.comment_lines.contains(&line)
            || self.documented_lines.contains(&line)
            || (is_blank && !is_in_string(&self.strings, self.line_end(line)))
    }

    /// Finds the start of the comment block immediately above `line`.
    fn comment_start(&self, line: usize) -> usize {
        (1..line)
            .rev()
            .take_while(|line| self.comment_lines.contains(line))
            .last()
            .unwrap_or(line)
    }

    /// If `line` ends inside a string or with a continuation backslash, try
    /// the end of the enclosing statement or header instead.
    fn trailing_comment_line(&self, line: usize) -> Option<usize> {
        let can_have_comment = |line: &usize| {
            let end = self.line_end(*line);
            !self.source[..usize::from(end)].ends_with('\\') && !is_in_string(&self.strings, end)
        };
        std::iter::once(line)
            .chain(
                self.header_lines
                    .iter()
                    .rev()
                    .filter(|lines| lines.contains(&line))
                    .map(|lines| *lines.end()),
            )
            .find(can_have_comment)
    }

    /// An ignore above a statement or at its end can cover several lines.
    /// Drop duplicate rules on those lines.
    fn remove_covered_rules(&mut self) {
        let mut above: Vec<(RangeInclusive<usize>, Vec<Rule>)> = Vec::new();
        for (line, rules) in &mut self.above {
            for (lines, covered_rules) in &above {
                if lines.contains(line) {
                    rules.retain(|rule| !covered_rules.contains(rule));
                }
            }
            let end = last_ignored_line(self.source, &self.headers, self.line_index, line - 1);
            above.push((*line..=end, rules.clone()));
        }
        self.above.retain(|_, rules| !rules.is_empty());
        let trailing = self.trailing.iter().filter_map(|(last_line, rules)| {
            let lines = self
                .header_lines
                .iter()
                .find(|lines| lines.end() == last_line)?;
            let is_multiline = lines.start() < last_line;
            is_multiline.then(|| (*lines.start()..=last_line - 1, rules.clone()))
        });
        for (lines, covered_rules) in above.into_iter().chain(trailing).collect::<Vec<_>>() {
            for (_, rules) in self.trailing.range_mut(lines) {
                rules.retain(|rule| !covered_rules.contains(rule));
            }
        }
        self.trailing.retain(|_, rules| !rules.is_empty());
    }

    fn insert(&self) -> String {
        let join = |rules: &[Rule]| {
            let names: Vec<&str> = rules.iter().map(|rule| rule.name()).collect();
            names.join(", ")
        };
        let mut insertions: Vec<(TextSize, String)> = self
            .extended
            .iter()
            .map(|(position, rules)| (*position, format!(", {}", join(rules))))
            .chain(self.above.iter().map(|(line, rules)| {
                let text = &self.source[self.line_index.line_range(*line)];
                let indentation = &text[..text.len() - text.trim_start().len()];
                let comment = format!("{indentation}# nagg: ignore[{}]\n", join(rules));
                (self.line_index.line_start(*line), comment)
            }))
            .chain(self.trailing.iter().map(|(line, rules)| {
                let comment = format!("  # nagg: ignore[{}]", join(rules));
                (self.line_end(*line), comment)
            }))
            .collect();
        insertions.sort_by_key(|(position, _)| *position);

        let mut text = String::with_capacity(self.source.len() + insertions.len() * 40);
        if !self.file_rules.is_empty() {
            text = format!("# nagg: file-ignore[{}]\n", join(&self.file_rules));
        }
        let mut previous = TextSize::new(0);
        for (position, insertion) in insertions {
            text.push_str(&self.source[TextRange::new(previous, position)]);
            text.push_str(&insertion);
            previous = position;
        }
        text.push_str(&self.source[usize::from(previous)..]);
        text
    }

    /// The end of the text on a line, without trailing whitespace.
    fn line_end(&self, line: usize) -> TextSize {
        let range = self.line_index.line_range(line);
        range.start() + TextSize::of(self.source[range].trim_end())
    }
}
