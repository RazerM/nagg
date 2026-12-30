//! Source text shared by the parser, linter and formatter.
//!
//! The parser only ever sees `\n` line endings and no byte order mark.
//! [`SourceFile`] strips both on the way in and [`SourceFile::encode`] puts
//! them back, so tools that rewrite a file don't change its encoding.

mod line_index;

pub use line_index::{LineColumn, LineIndex};

use std::string::FromUtf8Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    text: String,
    line_ending: LineEnding,
    has_byte_order_mark: bool,
    /// The text before normalisation, if the line endings were mixed.
    mixed_text: Option<String>,
}

const BYTE_ORDER_MARK: char = '\u{feff}';

impl SourceFile {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, FromUtf8Error> {
        String::from_utf8(bytes).map(Self::new)
    }

    pub fn new(mut text: String) -> Self {
        let has_byte_order_mark = text.starts_with(BYTE_ORDER_MARK);
        if has_byte_order_mark {
            text.remove(0);
        }
        let mut line_ending = LineEnding::Lf;
        let mut mixed_text = None;
        if memchr::memchr(b'\r', text.as_bytes()).is_some() {
            let crlf_count = text.matches("\r\n").count();
            let line_feed_count = memchr::memchr_iter(b'\n', text.as_bytes()).count();
            let is_mixed = crlf_count > 0 && crlf_count < line_feed_count;
            let normalized = text.replace("\r\n", "\n");
            // A file with mixed line endings is normalised to `\n`, unless a
            // carriage return before a line ending would become part of it.
            if crlf_count > 0 && (!is_mixed || normalized.contains("\r\n")) {
                line_ending = LineEnding::CrLf;
            }
            if is_mixed {
                mixed_text = Some(text);
            }
            text = normalized;
        }
        Self {
            text,
            line_ending,
            has_byte_order_mark,
            mixed_text,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    /// The contents of the file, with its line endings and byte order mark.
    pub fn original(&self) -> String {
        match &self.mixed_text {
            Some(text) if self.has_byte_order_mark => format!("{BYTE_ORDER_MARK}{text}"),
            Some(text) => text.clone(),
            None => self.encode(&self.text),
        }
    }

    /// Restores this file's line endings and byte order mark on `text`.
    pub fn encode(&self, text: &str) -> String {
        let mut encoded = String::with_capacity(text.len() + 3);
        if self.has_byte_order_mark {
            encoded.push(BYTE_ORDER_MARK);
        }
        match self.line_ending {
            LineEnding::Lf => encoded.push_str(text),
            LineEnding::CrLf => encoded.push_str(&text.replace('\n', "\r\n")),
        }
        encoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_and_byte_order_mark_round_trip() {
        let source = SourceFile::new("\u{feff}pass\r\npass\r\n".to_string());
        assert_eq!(source.text(), "pass\npass\n");
        assert_eq!(source.original(), "\u{feff}pass\r\npass\r\n");
        assert_eq!(source.encode("pass\n"), "\u{feff}pass\r\n");
    }

    #[test]
    fn mixed_line_endings_become_line_feeds() {
        let source = SourceFile::new("pass\r\npass\n".to_string());
        assert_eq!(source.text(), "pass\npass\n");
        assert_eq!(source.original(), "pass\r\npass\n");
        assert_eq!(source.encode("pass\n"), "pass\n");
    }

    #[test]
    fn carriage_returns_before_mixed_line_endings_are_kept() {
        let source = SourceFile::new("\u{feff}\"\r\r\n\"\npass\n".to_string());
        assert_eq!(source.text(), "\"\r\n\"\npass\n");
        assert_eq!(source.original(), "\u{feff}\"\r\r\n\"\npass\n");

        let encoded = source.encode(source.text());
        assert_eq!(encoded, "\u{feff}\"\r\r\n\"\r\npass\r\n");
        assert_eq!(SourceFile::new(encoded).text(), source.text());
    }
}
