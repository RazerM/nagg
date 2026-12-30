//! Syntax tree for GDScript.
//!
//! Nodes refer to the source by range instead of owning text. Parentheses are
//! kept as [`Expr::Paren`], and annotations are statements of their own that
//! precede the statement they apply to, so the tree has everything the
//! formatter needs without a separate concrete syntax tree.

pub mod comparable;
mod expression;
mod statement;
pub mod token;
pub mod visitor;

pub use expression::*;
pub use statement::*;
pub use text_size::{TextLen, TextRange, TextSize};
pub use token::{Token, TokenKind};

/// A node with a position in the source.
pub trait Ranged {
    fn range(&self) -> TextRange;

    fn start(&self) -> TextSize {
        self.range().start()
    }

    fn end(&self) -> TextSize {
        self.range().end()
    }
}

macro_rules! impl_ranged {
    ($($node:ty),* $(,)?) => {
        $(impl $crate::Ranged for $node {
            fn range(&self) -> $crate::TextRange {
                self.range
            }
        })*
    };
}
pub(crate) use impl_ranged;

#[derive(Clone, Debug)]
pub struct Module {
    pub range: TextRange,
    pub body: Vec<Stmt>,
}

/// A name in the source. The text is `&source[identifier.range]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identifier {
    pub range: TextRange,
}

impl Identifier {
    pub fn text<'src>(&self, source: &'src str) -> &'src str {
        &source[self.range]
    }
}

/// A type such as `Array[int]` or `Outer.Inner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeHint {
    pub range: TextRange,
}

/// How a declaration states its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeAnnotation {
    /// `name: Type`
    Explicit(TypeHint),
    /// `name :=`
    Inferred,
}

/// A comment, from its `#` to the end of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment {
    pub range: TextRange,
    /// Whether only whitespace precedes the comment on its line.
    pub is_own_line: bool,
}

impl_ranged!(Module, Identifier, TypeHint, Comment);
