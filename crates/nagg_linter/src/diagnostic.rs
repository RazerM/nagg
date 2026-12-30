use nagg_parser::ParseError;
use text_size::TextRange;

use crate::{Fix, Rule};

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub message: String,
    pub range: TextRange,
    /// One-based line the problem is reported at, where directives can
    /// suppress it.
    pub line: usize,
    pub fix: Option<Fix>,
}

#[derive(Clone, Debug)]
pub enum DiagnosticKind {
    Rule(Rule),
    ParseError(ParseError),
}

impl DiagnosticKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rule(rule) => rule.name(),
            Self::ParseError(error) => error.name(),
        }
    }

    pub fn help(&self) -> Option<&'static str> {
        match self {
            Self::Rule(_) => None,
            Self::ParseError(error) => error.help(),
        }
    }
}
