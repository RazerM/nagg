use std::fmt;

use nagg_ast::{Comment, Ranged};
use text_size::{TextRange, TextSize};

const PREFIX: &str = "nagg";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ignore,
    Disable,
    Enable,
    FileIgnore,
}

impl Action {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ignore" => Self::Ignore,
            "disable" => Self::Disable,
            "enable" => Self::Enable,
            "file-ignore" => Self::FileIgnore,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ignore => "ignore",
            Self::Disable => "disable",
            Self::Enable => "enable",
            Self::FileIgnore => "file-ignore",
        }
    }
}

/// A comment such as `# nagg: ignore[max-line-length] The reason`.
#[derive(Clone, Debug)]
pub struct SuppressionComment {
    pub action: Action,
    /// From the `#` to the end of the reason. A comment can have several of
    /// these parts, and others.
    pub range: TextRange,
    /// The names in the brackets.
    pub names: Vec<TextRange>,
    /// Whether nothing else is on the line, including other comments.
    pub is_alone: bool,
    /// Whether the line has no code.
    pub is_own_line: bool,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressionErrorKind {
    UnknownAction,
    MissingBracket,
    MissingName,
    FollowsCode(Action),
    IndentedFileIgnore,
    UnmatchedDisable,
    UnmatchedEnable,
}

#[derive(Clone, Copy, Debug)]
pub struct SuppressionError {
    pub kind: SuppressionErrorKind,
    pub range: TextRange,
}

impl fmt::Display for SuppressionErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction => formatter.write_str(
                "Expected \"ignore[...]\", \"disable[...]\", \"enable[...]\" or \"file-ignore[...]\" after \"nagg:\"",
            ),
            Self::MissingBracket => formatter.write_str("Expected \"]\" after rule names"),
            Self::MissingName => {
                formatter.write_str("Expected at least one rule name between the brackets")
            }
            Self::FollowsCode(action) => {
                write!(formatter, "\"{}\" has to be on its own line", action.name())
            }
            Self::IndentedFileIgnore => formatter.write_str("\"file-ignore\" can't be indented"),
            Self::UnmatchedDisable => formatter.write_str(
                "\"disable\" has no matching \"enable\" with the same rules and indentation",
            ),
            Self::UnmatchedEnable => formatter.write_str(
                "\"enable\" has no matching \"disable\" with the same rules and indentation",
            ),
        }
    }
}

pub(crate) fn parse_comment(
    source: &str,
    comment: Comment,
    line: usize,
) -> impl Iterator<Item = Result<SuppressionComment, SuppressionError>> {
    let text = &source[comment.range];
    let starts = text.match_indices('#').map(|(index, _)| index);
    let ends = starts.clone().skip(1).chain([text.len()]);
    starts.zip(ends).filter_map(move |(start, end)| {
        let part = text[start..end].trim_end();
        let content = part[1..]
            .trim_start()
            .strip_prefix(PREFIX)?
            .strip_prefix(':')?;
        let range = TextRange::at(comment.start() + size(start), TextSize::of(part));
        Some(
            parse_content(content, range)
                .map(|(action, names)| SuppressionComment {
                    action,
                    range,
                    names,
                    is_alone: comment.is_own_line && start == 0 && end == text.len(),
                    is_own_line: comment.is_own_line,
                    line,
                })
                .map_err(|kind| SuppressionError { kind, range }),
        )
    })
}

/// Parses `action[name, name] reason`, which is at the end of `range`.
fn parse_content(
    content: &str,
    range: TextRange,
) -> Result<(Action, Vec<TextRange>), SuppressionErrorKind> {
    let (action, rest) = content
        .split_once('[')
        .and_then(|(name, rest)| Some((Action::from_name(name.trim_start())?, rest)))
        .ok_or(SuppressionErrorKind::UnknownAction)?;
    let (list, _) = rest
        .split_once(']')
        .ok_or(SuppressionErrorKind::MissingBracket)?;

    let mut names = Vec::new();
    let mut position = range.end() - TextSize::of(rest);
    for item in list.split(',') {
        let name = item.trim();
        if !name.is_empty() {
            let indentation = item.len() - item.trim_start().len();
            names.push(TextRange::at(
                position + size(indentation),
                TextSize::of(name),
            ));
        }
        position += TextSize::of(item) + TextSize::of(',');
    }
    if names.is_empty() {
        return Err(SuppressionErrorKind::MissingName);
    }
    Ok((action, names))
}

fn size(length: usize) -> TextSize {
    TextSize::try_from(length).expect("source fits in 4 GiB")
}
