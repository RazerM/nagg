//! Lexer and parser for GDScript.
//!
//! This is a port of the tokenizer and parser in Godot 4.8. In particular it
//! tracks indentation the way Godot does. Indentation is ignored inside
//! brackets, except in the body of a multiline lambda, and the line after such
//! a body has to return to an indentation level that is still open. See
//! [`lexer`] for the details.

mod error;
mod lexer;
mod parser;

pub use error::{ParseError, ParseErrorKind};
pub use lexer::tokens;

use nagg_ast::{Comment, Module, TextRange};

#[derive(Clone, Debug)]
pub struct Parsed {
    pub module: Module,
    /// Every comment, in source order.
    pub comments: Vec<Comment>,
    /// Indentation ranges of lines starting with tabs in a space-indented
    /// script, or vice versa. Lines with insignificant indentation aren't
    /// included.
    pub inconsistent_indentation: Vec<TextRange>,
    /// Whether tabs and spaces are mixed in the indentation of a line. Godot
    /// rejects this if the indentation is significant.
    pub has_mixed_indentation: bool,
}

/// Parses `source`, which has to use `\n` line endings.
///
/// Reports every indentation error, plus the first syntax error unless an
/// indentation error comes before it and is the likely cause.
pub fn parse(source: &str) -> Result<Parsed, Vec<ParseError>> {
    parser::Parser::new(source).parse()
}
