//! Formatter for GDScript.
//!
//! The layout follows gdtoolkit's `gdformat`: code goes on one line if it fits
//! and is split at its outermost brackets or operators otherwise. The
//! exceptions are places where that layout isn't valid in Godot, mostly after
//! multiline lambdas inside brackets.
//!
//! [`format`] writes the code in a single pass over the syntax tree. It tries
//! the flat layout of an expression first, and returns to where it started if
//! that turns out to be too long. Comments aren't part of the tree. They are
//! put back at the end, next to the tokens that they were next to in the
//! source.

mod annotation;
mod block;
mod comments;
mod expression;
mod formatter;
mod links;
mod list;
mod number;
mod options;
mod output;
mod statement;
mod string;
mod unformatted;

use std::fmt;

use nagg_ast::Comment;
use nagg_ast::comparable::ComparableModule;
use nagg_parser::{ParseError, Parsed, parse};
use nagg_source_file::LineIndex;

pub use options::{FormatOptions, Indent};

/// Number of passes to reach a layout that doesn't change any more.
const MAX_PASSES: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The script doesn't parse.
    Parse(Vec<ParseError>),
    /// The formatted script doesn't parse.
    InvalidOutput(Vec<ParseError>),
    /// The formatted script has a different syntax tree.
    TreeDiffers,
    /// The formatted script has indentation with tabs and with spaces.
    MixedIndentation,
    /// Formatting didn't stabilise within `MAX_PASSES` passes.
    Unstable,
    /// The formatted script has a comment more often than the source.
    RepeatedComment(String),
    /// The formatted script is missing a comment.
    MissingComment(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(_) => formatter.write_str("the script has syntax errors"),
            Self::InvalidOutput(_) => formatter.write_str("formatted code has syntax errors"),
            Self::MixedIndentation => formatter.write_str("formatted code mixes tabs and spaces"),
            Self::TreeDiffers => formatter.write_str("formatted code has a different syntax tree"),
            Self::Unstable => formatter.write_str("formatting didn't stabilise"),
            Self::RepeatedComment(_) => formatter.write_str("formatting repeated a comment"),
            Self::MissingComment(_) => formatter.write_str("formatting dropped a comment"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Formats `source`, which has to use `\n` line endings.
pub fn format(source: &str, options: &FormatOptions) -> Result<String, FormatError> {
    let parsed = parse(source).map_err(FormatError::Parse)?;
    Ok(format_parsed(source, &parsed, options))
}

/// Formats `source` and makes sure that the result is a valid script that
/// means the same, has the same comments and doesn't change if it is formatted
/// again.
pub fn format_safely(source: &str, options: &FormatOptions) -> Result<String, FormatError> {
    let parsed = parse(source).map_err(FormatError::Parse)?;
    let mut formatted = format_parsed(source, &parsed, options);
    if formatted == source {
        return Ok(formatted);
    }

    // A comment without a line of its own in the layout ends up behind other
    // code. That can change what fits on a line and needs another pass.
    for _ in 0..MAX_PASSES {
        let formatted_parsed = check_output(source, &parsed, &formatted)?;
        let formatted_again = format_parsed(&formatted, &formatted_parsed, options);
        if formatted_again == formatted {
            return Ok(formatted);
        }
        formatted = formatted_again;
    }
    Err(FormatError::Unstable)
}

fn check_output(source: &str, parsed: &Parsed, formatted: &str) -> Result<Parsed, FormatError> {
    let formatted_parsed = parse(formatted).map_err(FormatError::InvalidOutput)?;
    if ComparableModule::new(&parsed.module, source)
        != ComparableModule::new(&formatted_parsed.module, formatted)
    {
        return Err(FormatError::TreeDiffers);
    }
    if !formatted_parsed.inconsistent_indentation.is_empty()
        || formatted_parsed.has_mixed_indentation
    {
        return Err(FormatError::MixedIndentation);
    }
    check_comments(
        source,
        &parsed.comments,
        formatted,
        &formatted_parsed.comments,
    )?;
    Ok(formatted_parsed)
}

/// Formats an already parsed script in one pass, without checking the output.
pub fn format_parsed(source: &str, parsed: &Parsed, options: &FormatOptions) -> String {
    let line_index = LineIndex::from_source_text(source);
    let mut formatter = formatter::Formatter::new(source, &line_index, &parsed.comments, *options);
    formatter.module(&parsed.module);
    let formatted = unformatted::restore_suppressed_code(
        source,
        parsed,
        &line_index,
        formatter.finish(),
        options.indent,
    );
    unformatted::restore_unformatted_regions(source, parsed, &line_index, formatted, options.indent)
}

/// Checks that no comment is lost or repeated. Comments that end up on the same line merge
/// into one.
fn check_comments(
    source: &str,
    comments: &[Comment],
    formatted: &str,
    formatted_comments: &[Comment],
) -> Result<(), FormatError> {
    let mut remaining: Vec<&str> = formatted_comments
        .iter()
        .map(|comment| formatted[comment.range].trim_end())
        .collect();
    let mut merged = Vec::new();
    let mut next = 0;
    for comment in comments {
        let text = source[comment.range].trim_end();
        // Comments are nearly always in the same order.
        let position = (next..remaining.len())
            .chain(0..next)
            .find(|index| remaining[*index] == text);
        match position {
            Some(index) => {
                remaining[index] = "";
                next = index + 1;
            }
            None => merged.push(text),
        }
    }
    // A short comment can be part of a longer one.
    merged.sort_by_key(|text| std::cmp::Reverse(text.len()));
    for text in merged {
        let Some((index, start)) = remaining
            .iter()
            .enumerate()
            .find_map(|(index, comment)| Some((index, comment.find(text)?)))
        else {
            return Err(FormatError::MissingComment(text.to_owned()));
        };
        let comment = remaining[index];
        remaining[index] = &comment[start + text.len()..];
        remaining.push(&comment[..start]);
    }
    match remaining.iter().find(|text| !text.trim().is_empty()) {
        Some(text) => Err(FormatError::RepeatedComment(text.trim().to_owned())),
        None => Ok(()),
    }
}
