use std::borrow::Cow;
use std::fmt;

use nagg_ast::TextRange;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub range: TextRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    Syntax(Cow<'static, str>),
    /// A line returns to an indentation that no enclosing block uses.
    InvalidDedent {
        /// Columns the line is indented by.
        found: usize,
        /// Indentation of the enclosing blocks, outermost first.
        expected: Vec<usize>,
        /// Whether the line ends the body of a lambda inside brackets.
        ends_lambda: bool,
    },
}

impl ParseError {
    pub(crate) fn syntax(message: impl Into<Cow<'static, str>>, range: TextRange) -> Self {
        Self {
            kind: ParseErrorKind::Syntax(message.into()),
            range,
        }
    }

    /// Stable name in the style of a lint rule.
    pub fn name(&self) -> &'static str {
        match self.kind {
            ParseErrorKind::Syntax(_) => "syntax-error",
            ParseErrorKind::InvalidDedent { .. } => "invalid-dedent",
        }
    }

    pub fn help(&self) -> Option<&'static str> {
        match self.kind {
            ParseErrorKind::InvalidDedent {
                ends_lambda: true, ..
            } => Some(
                "Godot ignores the indentation of brackets when a multiline lambda ends. Move the \
                 closing bracket to the end of the lambda's last line, or put a comma after the \
                 lambda's last statement",
            ),
            _ => None,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ParseErrorKind::Syntax(message) => formatter.write_str(message),
            ParseErrorKind::InvalidDedent {
                found,
                expected,
                ends_lambda,
            } => {
                write!(
                    formatter,
                    "Unindent to column {found} {}doesn't match an enclosing block, expected ",
                    if *ends_lambda {
                        "after a multiline lambda "
                    } else {
                        ""
                    },
                )?;
                for (index, level) in expected.iter().enumerate() {
                    match index {
                        0 => {}
                        _ if index + 1 == expected.len() => formatter.write_str(" or ")?,
                        _ => formatter.write_str(", ")?,
                    }
                    write!(formatter, "{level}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ParseError {}
