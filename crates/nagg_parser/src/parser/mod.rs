//! Recursive descent parser. Expressions use precedence climbing.

mod expression;
mod statement;

use nagg_ast::{
    Identifier, Module, Ranged, TextRange, TextSize, Token, TokenKind, TypeAnnotation, TypeHint,
};

use crate::Parsed;
use crate::error::ParseError;
use crate::lexer::{Lexer, LexerOutput};

/// Result of parsing something that is required. Errors are boxed because they
/// are rare and results are returned from every function.
type Result<T> = std::result::Result<T, Box<ParseError>>;

/// How deep statements and expressions can nest before the parser gives up
/// instead of overflowing the stack.
const MAX_DEPTH: usize = 400;

pub(crate) struct Parser<'src> {
    source: &'src str,
    lexer: Lexer<'src>,
    current: Token,
    previous: Token,
    /// Whether line breaks are insignificant, for every open bracket and
    /// lambda.
    multiline_stack: Vec<bool>,
    in_lambda: bool,
    /// Set once the body of a lambda is complete, until the parser consumes
    /// another token. It ends every statement and expression up to the lambda.
    lambda_ended: bool,
    depth: usize,
    /// Height of the syntax tree of the highest expression parsed since the
    /// expression around it started.
    expression_height: usize,
}

#[expect(
    clippy::unnecessary_box_returns,
    reason = "errors go straight into `Result`"
)]
impl<'src> Parser<'src> {
    pub(crate) fn new(source: &'src str) -> Self {
        let mut lexer = Lexer::new(source);
        let previous = Token {
            kind: TokenKind::Newline,
            range: TextRange::empty(TextSize::new(0)),
        };
        // A script that starts with blank lines or comments, or has nothing
        // else, can produce a line break before the first statement.
        let current = loop {
            let token = lexer.next_token();
            if token.kind != TokenKind::Newline {
                break token;
            }
        };
        Self {
            source,
            lexer,
            current,
            previous,
            multiline_stack: vec![false],
            in_lambda: false,
            lambda_ended: false,
            depth: 0,
            expression_height: 0,
        }
    }

    pub(crate) fn parse(mut self) -> std::result::Result<Parsed, Vec<ParseError>> {
        let result = self.parse_module();
        let LexerOutput {
            comments,
            inconsistent_indentation,
            has_mixed_indentation,
            mut errors,
        } = self.lexer.finish();
        match result {
            Ok(module) if errors.is_empty() => {
                return Ok(Parsed {
                    module,
                    comments,
                    inconsistent_indentation,
                    has_mixed_indentation,
                });
            }
            Ok(_) => {}
            // An error in the lexer often makes the parser fail as well.
            Err(error)
                if errors
                    .iter()
                    .any(|first| first.range.start() <= error.range.start()) => {}
            Err(error) => errors.push(*error),
        }
        errors.sort_by_key(|error| (error.range.start(), error.range.end()));
        Err(errors)
    }

    fn parse_module(&mut self) -> Result<Module> {
        let body = self.parse_class_body(true)?;
        if self.current.kind != TokenKind::EndOfFile {
            return Err(self.unexpected("the end of the file"));
        }
        Ok(Module {
            range: TextRange::new(TextSize::new(0), TextSize::of(self.source)),
            body,
        })
    }

    fn advance(&mut self) -> Token {
        self.lambda_ended = false;
        self.previous = self.current;
        if self.current.kind != TokenKind::EndOfFile {
            self.current = self.lexer.next_token();
        }
        self.previous
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.current.kind == kind
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        let is_match = self.at(kind);
        if is_match {
            self.advance();
        }
        is_match
    }

    /// Consumes a token of `kind`. `context` completes the sentence
    /// "Expected ... after the function name".
    fn expect(&mut self, kind: TokenKind, context: &str) -> Result<Token> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            Err(self.unexpected(&format!("`{}` {context}", kind.name())))
        }
    }

    fn eat_identifier(&mut self) -> Option<Identifier> {
        self.current.kind.is_identifier().then(|| Identifier {
            range: self.advance().range,
        })
    }

    fn expect_identifier(&mut self, description: &str) -> Result<Identifier> {
        self.eat_identifier()
            .ok_or_else(|| self.unexpected(description))
    }

    fn unexpected(&self, expected: &str) -> Box<ParseError> {
        let found = match self.current.kind {
            TokenKind::Newline => "the end of the line".to_string(),
            TokenKind::Indent => "an indented line".to_string(),
            TokenKind::Dedent => "an unindented line".to_string(),
            TokenKind::EndOfFile => "the end of the file".to_string(),
            TokenKind::String => "a string".to_string(),
            _ => format!("`{}`", &self.source[self.current.range]),
        };
        self.error(format!("Expected {expected}, found {found}"))
    }

    fn error(&self, message: impl Into<std::borrow::Cow<'static, str>>) -> Box<ParseError> {
        Box::new(ParseError::syntax(message, self.current.range))
    }

    fn is_at_end(&self) -> bool {
        self.at(TokenKind::EndOfFile)
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= MAX_DEPTH {
            return Err(self.error("Too many nested blocks or expressions"));
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    /// Enters brackets (`true`) or the body of a lambda (`false`).
    fn push_multiline(&mut self, is_multiline: bool) {
        self.multiline_stack.push(is_multiline);
        self.lexer.set_multiline_mode(is_multiline);
        if is_multiline {
            self.skip_layout_tokens();
        }
    }

    fn pop_multiline(&mut self) {
        self.multiline_stack.pop();
        self.lexer.set_multiline_mode(self.is_multiline());
    }

    fn is_multiline(&self) -> bool {
        self.multiline_stack.last().copied().unwrap_or(false)
    }

    /// Drops line breaks and indentation that were read ahead before the
    /// parser knew that they are insignificant.
    fn skip_layout_tokens(&mut self) {
        while matches!(
            self.current.kind,
            TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
        ) {
            self.current = self.lexer.next_token();
        }
    }

    fn is_statement_end(&self) -> bool {
        self.lambda_ended || self.in_lambda || self.current.kind.is_statement_end()
    }

    /// Consumes line breaks and semicolons after a statement.
    ///
    /// Inside a lambda anything can end a statement. If it isn't a line break
    /// or a semicolon it belongs to the expression around the lambda, so the
    /// lambda is over.
    fn end_statement(&mut self, statement: &str) -> Result<()> {
        let mut found = false;
        while self.is_statement_end() && !self.is_at_end() {
            if self.current.kind.is_statement_end() {
                self.advance();
                found = true;
            } else if self.lambda_ended {
                self.lambda_ended = false;
                found = true;
                break;
            } else {
                if !found {
                    self.lambda_ended = true;
                    found = true;
                }
                break;
            }
        }
        if found || self.is_at_end() {
            Ok(())
        } else {
            Err(self.unexpected(&format!("the end of the {statement}")))
        }
    }

    /// Parses `: Type` or the `:` of `:=`.
    fn parse_type_annotation(&mut self) -> Result<Option<TypeAnnotation>> {
        if !self.eat(TokenKind::Colon) {
            return Ok(None);
        }
        if self.at(TokenKind::Equal) {
            return Ok(Some(TypeAnnotation::Inferred));
        }
        Ok(Some(TypeAnnotation::Explicit(
            self.parse_type("a type after `:`")?,
        )))
    }

    fn parse_return_type(&mut self) -> Result<Option<TypeHint>> {
        if !self.eat(TokenKind::Arrow) {
            return Ok(None);
        }
        if self.at(TokenKind::Void) {
            let range = self.advance().range;
            return Ok(Some(TypeHint { range }));
        }
        Ok(Some(self.parse_type("a return type or `void` after `->`")?))
    }

    fn parse_type(&mut self, description: &str) -> Result<TypeHint> {
        let start = self.expect_identifier(description)?.start();
        self.parse_type_names()?;
        let name = &self.source[TextRange::new(start, self.previous.range.end())];
        if self.eat(TokenKind::BracketOpen) {
            let expected_count = match name {
                "Array" => 1,
                "Dictionary" => 2,
                _ => {
                    return Err(Box::new(ParseError::syntax(
                        "Only `Array` and `Dictionary` have element types",
                        self.previous.range,
                    )));
                }
            };
            let mut count = 0;
            loop {
                count += 1;
                self.expect_identifier("an element type")?;
                self.parse_type_names()?;
                if self.at(TokenKind::BracketOpen) {
                    return Err(self.error("Nested typed collections are not supported"));
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::BracketClose, "after the element type")?;
            if count != expected_count {
                return Err(Box::new(ParseError::syntax(
                    if expected_count == 1 {
                        "`Array` has exactly one element type"
                    } else {
                        "`Dictionary` has exactly two element types"
                    },
                    TextRange::new(start, self.previous.range.end()),
                )));
            }
        }
        Ok(TypeHint {
            range: TextRange::new(start, self.previous.range.end()),
        })
    }

    fn parse_type_names(&mut self) -> Result<()> {
        while self.eat(TokenKind::Period) {
            self.expect_identifier("a type name after `.`")?;
        }
        Ok(())
    }
}
