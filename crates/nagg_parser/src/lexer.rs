//! Tokenizer that the parser drives one token at a time.
//!
//! Whether a line break or a change of indentation is significant depends on
//! what is being parsed, so the parser switches [`Lexer::set_multiline_mode`]
//! on between brackets and off again for the body of a lambda.
//!
//! The indentation stack only holds levels of blocks and lambda bodies. A
//! bracket at the start of a line doesn't add a level, because nothing inside
//! brackets does. When a lambda body inside brackets ends with a line break,
//! the next line therefore has to be indented by one of the levels on the
//! stack, or not at all. This is an error, because the array's `[` isn't a
//! level:
//!
//! ```gdscript
//! func callbacks():
//!     return (
//!         [
//!             func():
//!                 pass
//!         ]
//!     )
//! ```

use nagg_ast::{Comment, TextRange, TextSize, Token, TokenKind};

use crate::error::{ParseError, ParseErrorKind};

/// Columns a tab counts as when comparing indentation.
const TAB_WIDTH: usize = 4;

/// Scans tokens for the lexer benchmark. Only the parser knows when to
/// switch indentation back on for a lambda inside brackets.
pub fn tokens(source: &str) -> impl Iterator<Item = Token> {
    let mut lexer = Lexer::new(source);
    std::iter::from_fn(move || {
        lexer.set_multiline_mode(!lexer.brackets.is_empty());
        let token = lexer.next_token();
        (token.kind != TokenKind::EndOfFile).then_some(token)
    })
}

pub(crate) struct LexerOutput {
    pub(crate) comments: Vec<Comment>,
    pub(crate) inconsistent_indentation: Vec<TextRange>,
    pub(crate) has_mixed_indentation: bool,
    pub(crate) errors: Vec<ParseError>,
}

pub(crate) struct Lexer<'src> {
    source: &'src str,
    /// Byte offset of the next character.
    offset: usize,
    /// Byte offset of the current line's first character.
    line_start: usize,
    is_multiline_mode: bool,
    is_line_continuation: bool,
    /// Whether a `+` or `-` after the last token is an operator with two
    /// operands. If not, it's part of a number that follows it directly.
    follows_operand: bool,
    /// Where the current logical line ended, until its token is produced.
    pending_newline: Option<usize>,
    /// Indents (positive) or dedents (negative) still to be produced.
    pending_indents: isize,
    indent_stack: Vec<usize>,
    /// First character of the first indented line.
    indent_character: Option<u8>,
    inconsistent_indentation: Vec<TextRange>,
    has_mixed_indentation: bool,
    /// Stacks saved at the start of lambdas inside brackets.
    saved_indent_stacks: Vec<Vec<usize>>,
    brackets: Vec<u8>,
    comments: Vec<Comment>,
    errors: Vec<ParseError>,
}

impl<'src> Lexer<'src> {
    pub(crate) fn new(source: &'src str) -> Self {
        Self {
            source,
            offset: 0,
            line_start: 0,
            is_multiline_mode: false,
            is_line_continuation: false,
            follows_operand: false,
            pending_newline: None,
            pending_indents: 0,
            indent_stack: Vec::new(),
            indent_character: None,
            inconsistent_indentation: Vec::new(),
            has_mixed_indentation: false,
            saved_indent_stacks: Vec::new(),
            brackets: Vec::new(),
            comments: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub(crate) fn finish(self) -> LexerOutput {
        LexerOutput {
            comments: self.comments,
            inconsistent_indentation: self.inconsistent_indentation,
            has_mixed_indentation: self.has_mixed_indentation,
            errors: self.errors,
        }
    }

    pub(crate) fn set_multiline_mode(&mut self, is_multiline_mode: bool) {
        self.is_multiline_mode = is_multiline_mode;
    }

    /// Remembers the open blocks before the body of a lambda inside brackets.
    pub(crate) fn push_expression_indented_block(&mut self) {
        self.saved_indent_stacks.push(self.indent_stack.clone());
    }

    /// Restores the open blocks from before the lambda. Its dedents may have
    /// closed blocks that the brackets are still part of.
    pub(crate) fn pop_expression_indented_block(&mut self) {
        if let Some(indent_stack) = self.saved_indent_stacks.pop() {
            self.indent_stack = indent_stack;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.offset).copied()
    }

    fn peek_nth(&self, count: usize) -> Option<u8> {
        self.source.as_bytes().get(self.offset + count).copied()
    }

    fn peek_char(&self) -> Option<char> {
        self.source[self.offset..].chars().next()
    }

    fn is_at_end(&self) -> bool {
        self.offset >= self.source.len()
    }

    /// Consumes `count` bytes. Reaching the end of the file ends the line and
    /// closes every block, even without a final newline.
    fn advance(&mut self, count: usize) {
        if self.is_at_end() {
            return;
        }
        self.offset += count;
        if self.is_at_end() {
            self.newline(true);
            self.check_indent();
        }
    }

    /// Records a line break that ends at the current offset.
    fn newline(&mut self, is_significant: bool) {
        if is_significant && !self.is_line_continuation && self.pending_newline.is_none() {
            self.pending_newline = Some(self.offset);
            self.follows_operand = false;
        }
        self.line_start = self.offset;
    }

    fn range(&self, start: usize) -> TextRange {
        range(start, self.offset)
    }

    fn token(&self, kind: TokenKind, start: usize) -> Token {
        Token {
            kind,
            range: self.range(start),
        }
    }

    fn push_error(&mut self, message: impl Into<std::borrow::Cow<'static, str>>, range: TextRange) {
        self.errors.push(ParseError::syntax(message, range));
    }

    fn close_all_blocks(&mut self) {
        self.pending_indents -= self.indent_stack.len().cast_signed();
        self.indent_stack.clear();
    }

    fn skip_comment(&mut self) {
        let start = self.offset;
        let rest = &self.source.as_bytes()[start..];
        let length = memchr::memchr(b'\n', rest).unwrap_or(rest.len());
        let is_own_line = self.source.as_bytes()[self.line_start..start]
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t'));
        self.comments.push(Comment {
            range: range(start, start + length),
            is_own_line,
        });
        self.advance(length);
    }

    /// Handles the start of a line. Skips blank and comment lines, then turns
    /// a change of indentation into pending indents or dedents.
    fn check_indent(&mut self) {
        if self.is_at_end() {
            self.close_all_blocks();
            return;
        }
        loop {
            let indentation_start = self.offset;
            let indentation = self.source.as_bytes()[self.offset..]
                .iter()
                .take_while(|byte| matches!(byte, b' ' | b'\t'))
                .count();
            if indentation > 0 {
                self.advance(indentation);
            }
            match self.peek() {
                None => {
                    self.close_all_blocks();
                    return;
                }
                Some(b'\n') => {
                    self.advance(1);
                    self.newline(false);
                    if self.is_at_end() {
                        return;
                    }
                    continue;
                }
                Some(b'#') => {
                    self.skip_comment();
                    if self.is_at_end() {
                        self.close_all_blocks();
                        return;
                    }
                    self.advance(1);
                    self.newline(false);
                    if self.is_at_end() {
                        return;
                    }
                    continue;
                }
                Some(_) => {}
            }
            if self.is_line_continuation || self.is_multiline_mode {
                return;
            }
            if indentation == 0 {
                self.close_all_blocks();
                return;
            }
            let character = self.source.as_bytes()[indentation_start];
            if *self.indent_character.get_or_insert(character) != character {
                self.inconsistent_indentation
                    .push(self.range(indentation_start));
            }
            let characters = &self.source.as_bytes()[indentation_start..self.offset];
            self.has_mixed_indentation |= characters.iter().any(|other| *other != character);
            let columns = characters
                .iter()
                .map(|byte| if *byte == b'\t' { TAB_WIDTH } else { 1 })
                .sum();
            self.change_indentation(columns, indentation_start);
            return;
        }
    }

    fn change_indentation(&mut self, columns: usize, line_start: usize) {
        let previous_columns = self.indent_stack.last().copied().unwrap_or(0);
        if columns == previous_columns {
            return;
        }
        if columns > previous_columns {
            self.indent_stack.push(columns);
            self.pending_indents += 1;
            return;
        }
        let expected: Vec<usize> = std::iter::once(0)
            .chain(self.indent_stack.iter().copied())
            .collect();
        while self.indent_stack.last().is_some_and(|top| *top > columns) {
            self.indent_stack.pop();
            self.pending_indents -= 1;
        }
        if self.indent_stack.last().copied().unwrap_or(0) != columns {
            let first_character = self.peek_char().map_or(0, char::len_utf8);
            self.errors.push(ParseError {
                kind: ParseErrorKind::InvalidDedent {
                    found: columns,
                    expected,
                    ends_lambda: !self.saved_indent_stacks.is_empty(),
                },
                range: range(line_start, self.offset + first_character),
            });
            // Keep the level, so that the rest of the block can be checked.
            self.indent_stack.push(columns);
        }
    }

    fn skip_whitespace(&mut self) {
        if self.pending_indents != 0 {
            return;
        }
        if self.offset == self.line_start {
            self.check_indent();
            return;
        }
        loop {
            match self.peek() {
                Some(b' ' | b'\t') => self.advance(1),
                Some(b'\n') => {
                    self.advance(1);
                    self.newline(true);
                    self.check_indent();
                }
                Some(b'#') => {
                    self.skip_comment();
                    if self.is_at_end() {
                        return;
                    }
                    self.advance(1);
                    self.newline(true);
                    self.check_indent();
                }
                _ => return,
            }
        }
    }

    pub(crate) fn next_token(&mut self) -> Token {
        loop {
            if let Some(token) = self.scan() {
                self.follows_operand = is_operand_end(token.kind);
                return token;
            }
        }
    }

    /// Produces a token, or nothing after a line continuation or an invalid
    /// character.
    fn scan(&mut self) -> Option<Token> {
        self.skip_whitespace();

        if let Some(end) = self.pending_newline.take()
            && !self.is_multiline_mode
        {
            let has_line_feed = end > 0 && self.source.as_bytes()[end - 1] == b'\n';
            return Some(Token {
                kind: TokenKind::Newline,
                range: range(end - usize::from(has_line_feed), end),
            });
        }

        if self.pending_indents > 0 {
            self.pending_indents -= 1;
            return Some(self.token(TokenKind::Indent, self.line_start));
        }
        if self.pending_indents < 0 {
            self.pending_indents += 1;
            return Some(self.token(TokenKind::Dedent, self.offset));
        }

        let start = self.offset;
        let Some(first) = self.peek() else {
            return Some(self.token(TokenKind::EndOfFile, start));
        };

        if first == b'\\' {
            self.advance(1);
            if self.peek() != Some(b'\n') {
                self.push_error("Expected a newline after `\\`", self.range(start));
                return None;
            }
            self.advance(1);
            self.newline(false);
            self.is_line_continuation = true;
            self.skip_whitespace();
            return None;
        }
        self.is_line_continuation = false;

        let kind = match first {
            b'0'..=b'9' => self.number(),
            b'.' if matches!(self.peek_nth(1), Some(b'0'..=b'9')) => self.number(),
            b'+' | b'-'
                if !self.follows_operand && matches!(self.peek_nth(1), Some(b'0'..=b'9')) =>
            {
                self.advance(1);
                self.number()
            }
            b'"' | b'\'' => self.string(0, false),
            b'r' if matches!(self.peek_nth(1), Some(b'"' | b'\'')) => self.string(1, true),
            b'&' | b'^' if matches!(self.peek_nth(1), Some(b'"' | b'\'')) => self.string(1, false),
            b'@' => {
                self.advance(1);
                let name_start = self.offset;
                self.skip_identifier();
                if self.offset == name_start {
                    self.push_error(
                        "Expected an annotation name after `@`",
                        self.range(name_start - 1),
                    );
                }
                TokenKind::Annotation
            }
            _ => {
                let character = self.peek_char()?;
                if is_identifier_start(character) {
                    self.skip_identifier();
                    let text = &self.source[start..self.offset];
                    if text == "_" {
                        TokenKind::Underscore
                    } else {
                        TokenKind::from_keyword(text).unwrap_or(TokenKind::Identifier)
                    }
                } else {
                    self.punctuation(first, character)?
                }
            }
        };
        Some(self.token(kind, start))
    }

    fn skip_identifier(&mut self) {
        let mut end = self.offset;
        while let Some(&byte) = self.source.as_bytes().get(end) {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => end += 1,
                0x80.. => {
                    let character = self.source[end..].chars().next().unwrap();
                    if !is_identifier_continue(character) {
                        break;
                    }
                    end += character.len_utf8();
                }
                _ => break,
            }
        }
        self.advance(end - self.offset);
    }

    fn punctuation(&mut self, first: u8, character: char) -> Option<TokenKind> {
        use TokenKind as Kind;

        let start = self.offset;
        let second = self.peek_nth(1);
        let third = self.peek_nth(2);
        let (kind, length) = match (first, second, third) {
            (b'~', _, _) => (Kind::Tilde, 1),
            (b',', _, _) => (Kind::Comma, 1),
            (b':', _, _) => (Kind::Colon, 1),
            (b';', _, _) => (Kind::Semicolon, 1),
            (b'$', _, _) => (Kind::Dollar, 1),
            (b'(', _, _) => (Kind::ParenOpen, 1),
            (b'[', _, _) => (Kind::BracketOpen, 1),
            (b'{', _, _) => (Kind::BraceOpen, 1),
            (b')', _, _) => (Kind::ParenClose, 1),
            (b']', _, _) => (Kind::BracketClose, 1),
            (b'}', _, _) => (Kind::BraceClose, 1),
            (b'!', Some(b'='), _) => (Kind::BangEqual, 2),
            (b'!', _, _) => (Kind::Bang, 1),
            (b'.', Some(b'.'), Some(b'.')) => (Kind::Ellipsis, 3),
            (b'.', Some(b'.'), _) => (Kind::PeriodPeriod, 2),
            (b'.', _, _) => (Kind::Period, 1),
            (b'+', Some(b'='), _) => (Kind::PlusEqual, 2),
            (b'+', _, _) => (Kind::Plus, 1),
            (b'-', Some(b'='), _) => (Kind::MinusEqual, 2),
            (b'-', Some(b'>'), _) => (Kind::Arrow, 2),
            (b'-', _, _) => (Kind::Minus, 1),
            (b'*', Some(b'*'), Some(b'=')) => (Kind::StarStarEqual, 3),
            (b'*', Some(b'*'), _) => (Kind::StarStar, 2),
            (b'*', Some(b'='), _) => (Kind::StarEqual, 2),
            (b'*', _, _) => (Kind::Star, 1),
            (b'/', Some(b'='), _) => (Kind::SlashEqual, 2),
            (b'/', _, _) => (Kind::Slash, 1),
            (b'%', Some(b'='), _) => (Kind::PercentEqual, 2),
            (b'%', _, _) => (Kind::Percent, 1),
            (b'^', Some(b'='), _) => (Kind::CaretEqual, 2),
            (b'^', _, _) => (Kind::Caret, 1),
            (b'&', Some(b'&'), _) => (Kind::AmpersandAmpersand, 2),
            (b'&', Some(b'='), _) => (Kind::AmpersandEqual, 2),
            (b'&', _, _) => (Kind::Ampersand, 1),
            (b'|', Some(b'|'), _) => (Kind::PipePipe, 2),
            (b'|', Some(b'='), _) => (Kind::PipeEqual, 2),
            (b'|', _, _) => (Kind::Pipe, 1),
            (b'=', Some(b'='), _) => (Kind::EqualEqual, 2),
            (b'=', _, _) => (Kind::Equal, 1),
            (b'<', Some(b'<'), Some(b'=')) => (Kind::LessLessEqual, 3),
            (b'<', Some(b'<'), _) => (Kind::LessLess, 2),
            (b'<', Some(b'='), _) => (Kind::LessEqual, 2),
            (b'<', _, _) => (Kind::Less, 1),
            (b'>', Some(b'>'), Some(b'=')) => (Kind::GreaterGreaterEqual, 3),
            (b'>', Some(b'>'), _) => (Kind::GreaterGreater, 2),
            (b'>', Some(b'='), _) => (Kind::GreaterEqual, 2),
            (b'>', _, _) => (Kind::Greater, 1),
            _ => {
                self.advance(character.len_utf8());
                self.push_error(
                    format!("Invalid character `{}`", character.escape_debug()),
                    self.range(start),
                );
                return None;
            }
        };

        // Seven or more `=`, `<`, or `>` in a row are treated as a merge
        // conflict marker.
        if matches!(
            kind,
            Kind::EqualEqual | Kind::LessLess | Kind::GreaterGreater
        ) {
            let run = self.source.as_bytes()[start..]
                .iter()
                .take_while(|byte| **byte == first)
                .count();
            if run >= 7 {
                self.advance(run);
                self.push_error("Unresolved merge conflict marker", self.range(start));
                return None;
            }
        }

        self.advance(length);
        match kind {
            Kind::ParenOpen | Kind::BracketOpen | Kind::BraceOpen => self.brackets.push(first),
            Kind::ParenClose => self.close_bracket(b'(', first, start),
            Kind::BracketClose => self.close_bracket(b'[', first, start),
            Kind::BraceClose => self.close_bracket(b'{', first, start),
            _ => {}
        }
        Some(kind)
    }

    fn close_bracket(&mut self, expected: u8, closing: u8, start: usize) {
        let closing = char::from(closing);
        match self.brackets.pop() {
            Some(opening) if opening == expected => {}
            Some(opening) => self.push_error(
                format!(
                    "Closing `{closing}` doesn't match the opening `{}`",
                    char::from(opening)
                ),
                self.range(start),
            ),
            None => self.push_error(format!("Unmatched closing `{closing}`"), self.range(start)),
        }
    }

    /// Skips digits, which single underscores can separate or follow. Returns
    /// whether there are any.
    fn skip_digits(&mut self, is_digit: fn(&u8) -> bool) -> bool {
        let start = self.offset;
        let bytes = self.source.as_bytes();
        let length = bytes[start..]
            .iter()
            .take_while(|byte| is_digit(byte) || **byte == b'_')
            .count();
        if length == 0 {
            return false;
        }
        self.advance(length);
        let digits = &bytes[start..self.offset];
        if digits[0] == b'_' {
            self.push_error("Expected a digit before `_`", range(start, start + 1));
        } else if let Some(position) = memchr::memmem::find(digits, b"__") {
            let position = start + position + 1;
            self.push_error(
                "A number can't have several underscores in a row",
                range(position, position + 1),
            );
        }
        true
    }

    fn number(&mut self) -> TokenKind {
        let start = self.offset;
        let radix_digit: Option<fn(&u8) -> bool> = match (self.peek(), self.peek_nth(1)) {
            (Some(b'0'), Some(b'x' | b'X')) => Some(u8::is_ascii_hexdigit),
            (Some(b'0'), Some(b'b' | b'B')) => Some(|byte| matches!(byte, b'0' | b'1')),
            _ => None,
        };
        if let Some(is_digit) = radix_digit {
            self.advance(2);
            if !self.skip_digits(is_digit) {
                self.push_error("Expected digits after the base prefix", self.range(start));
            }
            if self.peek() == Some(b'.') && self.peek_nth(1) != Some(b'.') {
                self.push_error(
                    "Only decimal numbers can have a decimal point",
                    range(self.offset, self.offset + 1),
                );
            }
        } else {
            self.skip_digits(u8::is_ascii_digit);
            // `1..` is a number followed by `..`.
            if self.peek() == Some(b'.') && self.peek_nth(1) != Some(b'.') {
                self.advance(1);
                self.skip_digits(u8::is_ascii_digit);
            }
            if matches!(self.peek(), Some(b'e' | b'E')) {
                self.advance(1);
                if matches!(self.peek(), Some(b'+' | b'-')) {
                    self.advance(1);
                }
                if !self.skip_digits(u8::is_ascii_digit) {
                    self.push_error("Expected digits in exponent", self.range(start));
                }
            }
        }
        if self.peek_char().is_some_and(is_identifier_continue) {
            self.skip_identifier();
            self.push_error("Invalid number literal", self.range(start));
        }
        TokenKind::Number
    }

    fn string(&mut self, prefix_length: usize, is_raw: bool) -> TokenKind {
        let start = self.offset;
        let bytes = self.source.as_bytes();
        let quote = bytes[start + prefix_length];
        let mut end = start + prefix_length + 1;
        let is_long = bytes[end..].starts_with(&[quote, quote]);
        if is_long {
            end += 2;
        }
        let mut has_unicode_escape = false;
        let is_terminated = loop {
            let Some(skipped) = memchr::memchr2(quote, b'\\', &bytes[end..]) else {
                break false;
            };
            end += skipped;
            if bytes[end] == b'\\' {
                // Raw strings don't have escapes, but a backslash still keeps
                // the next quote from ending the string.
                let escaped = self.source[end + 1..].chars().next();
                if !is_raw && escaped.is_some_and(|character| !is_escape(character)) {
                    self.errors.push(ParseError::syntax(
                        "Invalid escape in string",
                        range(end, end + 1 + escaped.map_or(0, char::len_utf8)),
                    ));
                }
                has_unicode_escape |= matches!(escaped, Some('u' | 'U'));
                end += 1 + escaped.map_or(0, char::len_utf8);
                if end >= bytes.len() {
                    break false;
                }
            } else if !is_long {
                end += 1;
                break true;
            } else if bytes[end + 1..].starts_with(&[quote, quote]) {
                end += 3;
                break true;
            } else {
                end += 1;
            }
        };
        if !is_terminated {
            let first_line = memchr::memchr(b'\n', &bytes[start..]).unwrap_or(bytes.len() - start);
            self.push_error("Unterminated string", range(start, start + first_line));
            end = bytes.len();
        } else if has_unicode_escape && !is_raw {
            self.check_unicode_escapes(start, end);
        }
        self.check_direction_characters(start, end);
        if let Some(last_newline) = memchr::memrchr(b'\n', &bytes[start..end]) {
            self.line_start = start + last_newline + 1;
        }
        self.advance(end - start);
        TokenKind::String
    }

    /// Reports `\u` and `\U` escapes with missing digits, and halves of UTF-16
    /// surrogate pairs without the other half.
    fn check_unicode_escapes(&mut self, start: usize, end: usize) {
        let bytes = self.source.as_bytes();
        let mut lead_surrogate = None;
        let mut offset = start;
        while offset < end {
            let escape_start = offset;
            let mut code = None;
            if bytes[offset] == b'\\' {
                let digit_count = match bytes[offset + 1] {
                    b'u' => 4,
                    b'U' => 6,
                    _ => 0,
                };
                offset += 2;
                if digit_count > 0 {
                    let found = bytes[offset..end]
                        .iter()
                        .take(digit_count)
                        .take_while(|byte| byte.is_ascii_hexdigit())
                        .count();
                    let digits = &self.source[offset..offset + found];
                    offset += found;
                    if found < digit_count {
                        self.push_error(
                            format!(
                                "Expected {digit_count} hexadecimal digits after `\\{}`",
                                if digit_count == 4 { 'u' } else { 'U' }
                            ),
                            range(escape_start, offset),
                        );
                    } else {
                        code = u32::from_str_radix(digits, 16).ok();
                    }
                }
            } else {
                offset += 1;
            }
            let is_trail = matches!(code, Some(0xdc00..=0xdfff));
            let unpaired = match lead_surrogate.take() {
                Some(_) if is_trail => None,
                None if is_trail => Some(range(escape_start, offset)),
                lead => lead,
            };
            if let Some(unpaired) = unpaired {
                self.push_error("Incomplete UTF-16 surrogate pair", unpaired);
            }
            if matches!(code, Some(0xd800..=0xdbff)) {
                lead_surrogate = Some(range(escape_start, offset));
            }
        }
    }

    /// Reports invisible characters that change the direction of the text, which
    /// can make a string look like something else.
    fn check_direction_characters(&mut self, start: usize, end: usize) {
        // All of them start with this byte in UTF-8.
        for position in memchr::memchr_iter(0xe2, &self.source.as_bytes()[start..end]) {
            let position = start + position;
            let Some(character) = self.source[position..].chars().next() else {
                continue;
            };
            if matches!(
                character,
                '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            ) {
                self.push_error(
                    format!(
                        "Invisible text direction character in a string, write it as `\\u{:04x}`",
                        u32::from(character)
                    ),
                    range(position, position + character.len_utf8()),
                );
            }
        }
    }
}

fn range(start: usize, end: usize) -> TextRange {
    TextRange::new(text_size(start), text_size(end))
}

fn text_size(offset: usize) -> TextSize {
    TextSize::try_from(offset).expect("source fits in 4 GiB")
}

fn is_operand_end(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Identifier
            | TokenKind::Literal
            | TokenKind::Number
            | TokenKind::String
            | TokenKind::SelfKeyword
            | TokenKind::BracketClose
            | TokenKind::BraceClose
            | TokenKind::ParenClose
            | TokenKind::ConstPi
            | TokenKind::ConstTau
            | TokenKind::ConstInf
            | TokenKind::ConstNan
    )
}

fn is_escape(character: char) -> bool {
    matches!(
        character,
        'a' | 'b' | 'f' | 'n' | 'r' | 't' | 'v' | '\'' | '"' | '\\' | 'u' | 'U' | '\n'
    )
}

fn is_identifier_start(character: char) -> bool {
    if character.is_ascii() {
        character.is_ascii_alphabetic() || character == '_'
    } else {
        unicode_ident::is_xid_start(character)
    }
}

fn is_identifier_continue(character: char) -> bool {
    if character.is_ascii() {
        character.is_ascii_alphanumeric() || character == '_'
    } else {
        unicode_ident::is_xid_continue(character)
    }
}
