use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indent {
    Tab,
    Spaces(usize),
}

impl Indent {
    /// Columns that one level takes up.
    pub(crate) fn width(self) -> usize {
        match self {
            Self::Tab => 4,
            Self::Spaces(count) => count,
        }
    }

    pub(crate) fn text(self) -> Cow<'static, str> {
        match self {
            Self::Tab => Cow::Borrowed("\t"),
            Self::Spaces(count) => Cow::Owned(" ".repeat(count)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatOptions {
    /// Columns to stay within where possible.
    pub line_length: usize,
    pub indent: Indent,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            line_length: 100,
            indent: Indent::Tab,
        }
    }
}
