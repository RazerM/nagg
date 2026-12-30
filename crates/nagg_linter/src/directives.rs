//! gdtoolkit's comments that turn rules off, such as
//! `# gdlint: ignore=function-name`.
//!
//! - `ignore` applies to its own line and the next one.
//! - `disable` applies from its line on, or from the next line if it follows
//!   code, up to the first `enable` of the same rule.

use std::ops::RangeInclusive;

use nagg_ast::Comment;
use nagg_source_file::LineIndex;

#[derive(Debug, Default)]
pub(crate) struct Directives<'src> {
    suppressions: Vec<(&'src str, RangeInclusive<usize>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Ignore,
    Disable,
    Enable,
}

impl<'src> Directives<'src> {
    pub(crate) fn from_comments(
        source: &'src str,
        comments: &[Comment],
        line_index: &LineIndex,
    ) -> Self {
        if memchr::memmem::find(source.as_bytes(), b"gdlint").is_none() {
            return Self::default();
        }
        let mut suppressions = Vec::new();
        let mut disabled: Vec<(&str, usize)> = Vec::new();
        for comment in comments {
            let line = line_index.line(comment.range.start());
            for (action, names) in parse_comment(&source[comment.range]) {
                for name in names {
                    match action {
                        Action::Ignore => suppressions.push((name, line..=line + 1)),
                        Action::Disable => {
                            disabled.push((name, line + usize::from(!comment.is_own_line)));
                        }
                        Action::Enable => disabled.retain(|(disabled_name, start)| {
                            let ends_here = *disabled_name == name && *start <= line;
                            if ends_here {
                                suppressions.push((name, *start..=line));
                            }
                            !ends_here
                        }),
                    }
                }
            }
        }
        suppressions.extend(
            disabled
                .into_iter()
                .map(|(name, start)| (name, start..=usize::MAX)),
        );
        Self { suppressions }
    }

    pub(crate) fn is_suppressed(&self, rule_name: &str, line: usize) -> bool {
        self.suppressions
            .iter()
            .any(|(name, lines)| *name == rule_name && lines.contains(&line))
    }
}

/// Finds the first directive of each kind in a comment.
fn parse_comment(comment: &str) -> impl Iterator<Item = (Action, impl Iterator<Item = &str>)> {
    [Action::Enable, Action::Ignore, Action::Disable]
        .into_iter()
        .filter_map(move |action| {
            let names = comment
                .match_indices('#')
                .find_map(|(index, _)| parse_directive(&comment[index + 1..], action))?;
            Some((action, names.split(',').map(str::trim)))
        })
}

fn parse_directive(comment: &str, action: Action) -> Option<&str> {
    let action_name = match action {
        Action::Ignore => "ignore",
        Action::Disable => "disable",
        Action::Enable => "enable",
    };
    let names = comment
        .trim_start()
        .strip_prefix("gdlint")?
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix(action_name)?
        .trim_start()
        .strip_prefix('=')?;
    (!names.trim().is_empty()).then_some(names)
}
