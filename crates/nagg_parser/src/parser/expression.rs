use nagg_ast::{
    Arguments, DictionaryEntry, DictionaryStyle, Expr, ExprArray, ExprAssignment, ExprAttribute,
    ExprAwait, ExprBinary, ExprCall, ExprCast, ExprDictionary, ExprGetNode, ExprLambda, ExprParen,
    ExprString, ExprSubscript, ExprTernary, ExprTypeTest, ExprUnary, Identifier, NodePathPart,
    Operator, OperatorKind, PatternBinding, Precedence, Ranged, StringKind, TextRange, TokenKind,
    TypeTest,
};

use super::{Parser, Result};
use crate::error::ParseError;

/// How deep the syntax tree of an expression can be. `a.b().c()` nests as well,
/// although it isn't nested in the source.
const MAX_HEIGHT: usize = 2000;

/// Which `=` ends an expression or is part of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AssignmentMode {
    /// An expression statement, which can be an assignment.
    Allowed,
    /// `=` is a mistake.
    Forbidden,
    /// `=` separates a dictionary key from its value.
    Stop,
}

impl Parser<'_> {
    pub(super) fn parse_expression(&mut self, description: &str) -> Result<Expr> {
        self.try_parse_expression()?
            .ok_or_else(|| self.unexpected(description))
    }

    pub(super) fn try_parse_expression(&mut self) -> Result<Option<Expr>> {
        self.parse_precedence(Precedence::Assignment, AssignmentMode::Forbidden)
    }

    /// Like [`Self::try_parse_expression`], but allows an assignment.
    pub(super) fn try_parse_expression_statement(&mut self) -> Result<Option<Expr>> {
        self.parse_precedence(Precedence::Assignment, AssignmentMode::Allowed)
    }

    fn parse_operand(&mut self, precedence: Precedence, operator: &str) -> Result<Expr> {
        self.parse_precedence(precedence, AssignmentMode::Forbidden)?
            .ok_or_else(|| self.unexpected(&format!("an expression after `{operator}`")))
    }

    fn parse_precedence(
        &mut self,
        precedence: Precedence,
        assignment_mode: AssignmentMode,
    ) -> Result<Option<Expr>> {
        let height_before = std::mem::take(&mut self.expression_height);
        self.nested(|parser| {
            // Switch modes before reading past the bracket.
            if matches!(
                parser.current.kind,
                TokenKind::ParenOpen | TokenKind::BraceOpen | TokenKind::BracketOpen
            ) {
                parser.push_multiline(true);
            }
            let Some(mut expression) = parser.parse_prefix()? else {
                parser.expression_height = height_before;
                return Ok(None);
            };
            loop {
                // At this point it's the height of the highest operand.
                parser.expression_height += 1;
                if parser.expression_height > MAX_HEIGHT {
                    return Err(parser.error("Too many nested expressions or operators"));
                }
                let kind = parser.current.kind;
                let infix_precedence = Precedence::of_infix(kind);
                if infix_precedence == Precedence::None
                    || precedence > infix_precedence
                    || parser.lambda_ended
                    || (assignment_mode == AssignmentMode::Stop && kind == TokenKind::Equal)
                {
                    parser.expression_height = parser.expression_height.max(height_before);
                    return Ok(Some(expression));
                }
                if matches!(kind, TokenKind::ParenOpen | TokenKind::BracketOpen) {
                    parser.push_multiline(true);
                }
                expression = parser.parse_infix(expression, infix_precedence, assignment_mode)?;
            }
        })
    }

    fn parse_prefix(&mut self) -> Result<Option<Expr>> {
        let token = self.current;
        let expression = match token.kind {
            TokenKind::Number => {
                self.advance();
                Expr::Number(token.range)
            }
            TokenKind::String => {
                self.advance();
                Expr::String(self.string(token.range))
            }
            TokenKind::SelfKeyword | TokenKind::Literal => {
                self.advance();
                Expr::Name(Identifier { range: token.range })
            }
            TokenKind::Preload => {
                self.advance();
                let callee = Expr::Name(Identifier { range: token.range });
                let call = self.parse_keyword_call(callee)?;
                check_argument_count(&call, 1..=1, "`preload` takes one argument")?;
                call
            }
            TokenKind::Super => {
                self.advance();
                let mut callee = Expr::Name(Identifier { range: token.range });
                if self.eat(TokenKind::Period) {
                    let attribute = self.expect_identifier("a function name after `super.`")?;
                    callee = Expr::Attribute(Box::new(ExprAttribute {
                        range: callee.range().cover(attribute.range),
                        value: callee,
                        attribute,
                    }));
                }
                self.parse_keyword_call(callee)?
            }
            TokenKind::Await => {
                self.advance();
                let value = self.parse_operand(Precedence::Await, "await")?;
                Expr::Await(Box::new(ExprAwait {
                    range: token.range.cover(value.range()),
                    value,
                }))
            }
            TokenKind::Minus | TokenKind::Plus => self.parse_unary(Precedence::Sign)?,
            TokenKind::Tilde => self.parse_unary(Precedence::BitNot)?,
            TokenKind::Not | TokenKind::Bang => self.parse_unary(Precedence::LogicNot)?,
            TokenKind::ParenOpen => self.parse_grouping()?,
            TokenKind::BracketOpen => self.parse_array()?,
            TokenKind::BraceOpen => self.parse_dictionary()?,
            TokenKind::Dollar | TokenKind::Percent => self.parse_get_node()?,
            TokenKind::Func => self.parse_lambda()?,
            TokenKind::Yield => {
                return Err(self.error("`yield` was removed in Godot 4, use `await` instead"));
            }
            kind if kind.is_identifier() => {
                self.advance();
                Expr::Name(Identifier { range: token.range })
            }
            _ => return Ok(None),
        };
        Ok(Some(expression))
    }

    pub(super) fn string(&self, range: TextRange) -> ExprString {
        let kind = match self.source.as_bytes()[usize::from(range.start())] {
            b'r' => StringKind::Raw,
            b'&' => StringKind::StringName,
            b'^' => StringKind::NodePath,
            _ => StringKind::Regular,
        };
        ExprString { range, kind }
    }

    /// Whether the next token is a string, not a `StringName` or `NodePath`.
    pub(super) fn at_plain_string(&self) -> bool {
        self.at(TokenKind::String)
            && matches!(
                self.string(self.current.range).kind,
                StringKind::Regular | StringKind::Raw
            )
    }

    /// Whether the name is one that can't be called or assigned to.
    fn is_value_keyword(&self, name: Identifier) -> bool {
        matches!(name.text(self.source), "self" | "true" | "false" | "null")
    }

    fn parse_unary(&mut self, precedence: Precedence) -> Result<Expr> {
        let token = self.advance();
        let operand = self.parse_operand(precedence, token.kind.name())?;
        Ok(Expr::Unary(Box::new(ExprUnary {
            range: token.range.cover(operand.range()),
            operator: Operator {
                kind: OperatorKind::Token(token.kind),
                range: token.range,
            },
            operand,
        })))
    }

    fn parse_infix(
        &mut self,
        left: Expr,
        precedence: Precedence,
        assignment_mode: AssignmentMode,
    ) -> Result<Expr> {
        let token = self.advance();
        match token.kind {
            TokenKind::ParenOpen => {
                let is_callee = match left.without_parentheses() {
                    Expr::Name(name) => !self.is_value_keyword(*name),
                    Expr::Attribute(_) => true,
                    _ => false,
                };
                if !is_callee {
                    return Err(Box::new(ParseError::syntax(
                        "Cannot call an expression, use `.call()` if it's a Callable",
                        token.range,
                    )));
                }
                self.finish_call(left, token.range)
            }
            TokenKind::BracketOpen => {
                let index = self.parse_expression("an expression after `[`")?;
                self.pop_multiline();
                let close = self.expect(TokenKind::BracketClose, "after the index")?;
                Ok(Expr::Subscript(Box::new(ExprSubscript {
                    range: left.range().cover(close.range),
                    value: left,
                    bracket: token.range,
                    index,
                })))
            }
            TokenKind::Period => {
                if !self.current.kind.is_node_name() {
                    return Err(self.unexpected("a name after `.`"));
                }
                let attribute = Identifier {
                    range: self.advance().range,
                };
                Ok(Expr::Attribute(Box::new(ExprAttribute {
                    range: left.range().cover(attribute.range),
                    value: left,
                    attribute,
                })))
            }
            TokenKind::As => {
                let type_hint = self.parse_type("a type after `as`")?;
                let range = left.range().cover(type_hint.range);
                let mut cast = match left {
                    Expr::Cast(cast) => cast,
                    _ => Box::new(ExprCast {
                        range,
                        value: left,
                        types: Vec::new(),
                    }),
                };
                cast.range = range;
                cast.types.push(type_hint);
                Ok(Expr::Cast(cast))
            }
            TokenKind::Is => {
                let is_negated = self.eat(TokenKind::Not);
                let type_hint = self.parse_type("a type after `is`")?;
                let range = left.range().cover(type_hint.range);
                let mut type_test = match left {
                    Expr::TypeTest(type_test) => type_test,
                    _ => Box::new(ExprTypeTest {
                        range,
                        value: left,
                        tests: Vec::new(),
                    }),
                };
                type_test.range = range;
                type_test.tests.push(TypeTest {
                    is_negated,
                    type_hint,
                });
                Ok(Expr::TypeTest(type_test))
            }
            TokenKind::If => {
                let test = self.parse_operand(Precedence::Ternary, "if")?;
                self.expect(TokenKind::Else, "after the ternary condition")?;
                let orelse = self.parse_operand(Precedence::Ternary, "else")?;
                Ok(Expr::Ternary(Box::new(ExprTernary {
                    range: left.range().cover(orelse.range()),
                    body: left,
                    test,
                    orelse,
                })))
            }
            _ if precedence == Precedence::Assignment => {
                if assignment_mode != AssignmentMode::Allowed {
                    return Err(Box::new(ParseError::syntax(
                        "Assignment is not allowed inside an expression",
                        token.range,
                    )));
                }
                let is_target = match left.without_parentheses() {
                    Expr::Name(name) => !self.is_value_keyword(*name),
                    Expr::Attribute(_) | Expr::Subscript(_) => true,
                    _ => false,
                };
                if !is_target {
                    return Err(Box::new(ParseError::syntax(
                        "Only a name, an attribute or a subscript can be assigned to",
                        left.range(),
                    )));
                }
                let value =
                    self.parse_expression(&format!("an expression after `{}`", token.kind.name()))?;
                Ok(Expr::Assignment(Box::new(ExprAssignment {
                    range: left.range().cover(value.range()),
                    target: left,
                    operator: Operator {
                        kind: OperatorKind::Token(token.kind),
                        range: token.range,
                    },
                    value,
                })))
            }
            _ => {
                let operator = if token.kind == TokenKind::Not {
                    let in_token = self.expect(TokenKind::In, "after `not`")?;
                    Operator {
                        kind: OperatorKind::NotIn,
                        range: token.range.cover(in_token.range),
                    }
                } else {
                    Operator {
                        kind: OperatorKind::Token(token.kind),
                        range: token.range,
                    }
                };
                let right = self.parse_operand(precedence.next(), operator.kind.as_str())?;
                let range = left.range().cover(right.range());
                let mut binary = match left {
                    Expr::Binary(binary) if binary.precedence == precedence => binary,
                    _ => Box::new(ExprBinary {
                        range,
                        precedence,
                        first: left,
                        rest: Vec::with_capacity(1),
                    }),
                };
                binary.range = range;
                binary.rest.push((operator, right));
                Ok(Expr::Binary(binary))
            }
        }
    }

    /// Parses the arguments of a keyword that can only be called, such as
    /// `preload`.
    pub(super) fn parse_keyword_call(&mut self, callee: Expr) -> Result<Expr> {
        self.push_multiline(true);
        let name = self.source[callee.range()].to_string();
        let open = self.expect(TokenKind::ParenOpen, &format!("after `{name}`"))?;
        self.finish_call(callee, open.range)
    }

    fn finish_call(&mut self, callee: Expr, open: TextRange) -> Result<Expr> {
        let arguments = self.finish_arguments(open)?;
        Ok(Expr::Call(Box::new(ExprCall {
            range: callee.range().cover(arguments.range),
            callee,
            arguments,
        })))
    }

    pub(super) fn finish_arguments(&mut self, open: TextRange) -> Result<Arguments> {
        let (arguments, has_trailing_comma) = self.parse_list(TokenKind::ParenClose, |parser| {
            parser.parse_expression("an argument or `)`")
        })?;
        self.pop_multiline();
        let close = self.expect(TokenKind::ParenClose, "or `,` after the argument")?;
        Ok(Arguments {
            range: open.cover(close.range),
            arguments,
            has_trailing_comma,
        })
    }

    /// Parses comma-separated items up to `close`, which stays unconsumed.
    /// Also returns whether there is a trailing comma.
    pub(super) fn parse_list<T>(
        &mut self,
        close: TokenKind,
        mut parse_item: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<(Vec<T>, bool)> {
        let mut items = Vec::new();
        while !self.at(close) {
            items.push(parse_item(self)?);
            if !self.eat(TokenKind::Comma) {
                return Ok((items, false));
            }
        }
        let has_trailing_comma = !items.is_empty();
        Ok((items, has_trailing_comma))
    }

    fn parse_grouping(&mut self) -> Result<Expr> {
        let open = self.advance();
        let expression = self.parse_expression("an expression after `(`")?;
        self.pop_multiline();
        let close = self.expect(TokenKind::ParenClose, "after the expression")?;
        Ok(Expr::Paren(Box::new(ExprParen {
            range: open.range.cover(close.range),
            expression,
        })))
    }

    fn parse_array(&mut self) -> Result<Expr> {
        let open = self.advance();
        let (elements, has_trailing_comma) = self
            .parse_list(TokenKind::BracketClose, |parser| {
                parser.parse_expression("an element or `]`")
            })?;
        self.pop_multiline();
        let close = self.expect(TokenKind::BracketClose, "or `,` after the element")?;
        Ok(Expr::Array(Box::new(ExprArray {
            range: open.range.cover(close.range),
            elements,
            has_trailing_comma,
        })))
    }

    fn parse_dictionary(&mut self) -> Result<Expr> {
        let open = self.advance();
        let mut style = None;
        let (entries, has_trailing_comma) = self.parse_list(TokenKind::BraceClose, |parser| {
            let key = parser
                .parse_precedence(Precedence::Assignment, AssignmentMode::Stop)?
                .ok_or_else(|| parser.unexpected("a key or `}`"))?;
            let entry_style = match parser.current.kind {
                TokenKind::Colon => DictionaryStyle::Colon,
                TokenKind::Equal => DictionaryStyle::Equal,
                _ => return Err(parser.unexpected("`:` or `=` after the key")),
            };
            if *style.get_or_insert(entry_style) != entry_style {
                return Err(parser.error("A dictionary cannot mix `:` and `=`"));
            }
            let is_equal_key = match key.without_parentheses() {
                Expr::Name(name) => !parser.is_value_keyword(*name),
                Expr::String(string) => {
                    matches!(string.kind, StringKind::Regular | StringKind::Raw)
                }
                _ => false,
            };
            if entry_style == DictionaryStyle::Equal && !is_equal_key {
                return Err(Box::new(ParseError::syntax(
                    "Expected a name or a string as the key before `=`",
                    key.range(),
                )));
            }
            parser.advance();
            let value = parser.parse_expression("a value")?;
            Ok(DictionaryEntry {
                range: key.range().cover(value.range()),
                key,
                value: Some(value),
            })
        })?;
        self.pop_multiline();
        let close = self.expect(TokenKind::BraceClose, "or `,` after the value")?;
        Ok(Expr::Dictionary(Box::new(ExprDictionary {
            range: open.range.cover(close.range),
            style: style.unwrap_or(DictionaryStyle::Colon),
            entries,
            has_trailing_comma,
        })))
    }

    /// Parses `$A/B`, `$"A/B"`, `%Unique` and combinations such as `$A/%B`.
    fn parse_get_node(&mut self) -> Result<Expr> {
        #[derive(PartialEq)]
        enum State {
            Start,
            Slash,
            Percent,
            Name,
        }

        let start = self.advance();
        let mut parts = Vec::with_capacity(2);
        parts.push(NodePathPart::Token(start.range));
        if start.kind == TokenKind::Dollar && self.eat(TokenKind::Slash) {
            parts.push(NodePathPart::Token(self.previous.range));
        }
        let mut state = State::Start;
        loop {
            if self.previous.kind == TokenKind::Percent {
                if state != State::Start && state != State::Slash {
                    return Err(
                        self.error("`%` can only be at the start of a node name, after `$` or `/`")
                    );
                }
                state = State::Percent;
            } else if self.previous.kind == TokenKind::Slash {
                if state != State::Start && state != State::Name {
                    return Err(self.error(
                        "`/` can only be at the start of a node path or after a node name",
                    ));
                }
                state = State::Slash;
            }
            if self.at(TokenKind::String) {
                if !self.at_plain_string() {
                    return Err(self.unexpected("a node path"));
                }
                let range = self.advance().range;
                parts.push(NodePathPart::String(self.string(range)));
                state = State::Name;
            } else if self.current.kind.is_node_name() {
                parts.push(NodePathPart::Token(self.advance().range));
                state = State::Name;
            } else if !self.at(TokenKind::Slash) && !self.at(TokenKind::Percent) {
                return Err(self.unexpected("a node name"));
            }
            if !self.eat(TokenKind::Slash) && !self.eat(TokenKind::Percent) {
                break;
            }
            parts.push(NodePathPart::Token(self.previous.range));
        }
        Ok(Expr::GetNode(Box::new(ExprGetNode {
            range: start.range.cover(self.previous.range),
            parts,
        })))
    }

    fn parse_lambda(&mut self) -> Result<Expr> {
        let start = self.advance();
        let name = self.eat_identifier();

        let is_inside_brackets = self.is_multiline();
        self.push_multiline(false);
        if is_inside_brackets {
            self.lexer.push_expression_indented_block();
        }

        self.push_multiline(true);
        let open = self.expect(TokenKind::ParenOpen, "after `func`")?;
        let parameters = self.finish_parameters(open.range, true)?;
        let returns = self.parse_return_type()?;
        let colon = self.expect(TokenKind::Colon, "after the lambda's parameters")?;

        let was_in_lambda = std::mem::replace(&mut self.in_lambda, true);
        let body = self.parse_suite("the lambda", true)?;
        self.pop_multiline();
        if is_inside_brackets {
            self.skip_layout_tokens();
            self.lexer.pop_expression_indented_block();
        }
        self.in_lambda = was_in_lambda;

        Ok(Expr::Lambda(Box::new(ExprLambda {
            range: start.range.cover(colon.range).cover(body.range),
            name,
            parameters,
            returns,
            header_end: colon.range.end(),
            body,
        })))
    }

    pub(super) fn parse_pattern(&mut self) -> Result<Expr> {
        self.nested(|parser| {
            let token = parser.current;
            match token.kind {
                TokenKind::Var => {
                    parser.advance();
                    let name = parser.expect_identifier("a name after `var`")?;
                    Ok(Expr::PatternBinding(PatternBinding {
                        range: token.range.cover(name.range),
                        name,
                    }))
                }
                TokenKind::Underscore => {
                    parser.advance();
                    Ok(Expr::PatternWildcard(token.range))
                }
                TokenKind::PeriodPeriod => {
                    parser.advance();
                    Ok(Expr::PatternRest(token.range))
                }
                TokenKind::BracketOpen => {
                    parser.push_multiline(true);
                    parser.advance();
                    let (elements, has_trailing_comma) =
                        parser.parse_list(TokenKind::BracketClose, Self::parse_pattern)?;
                    check_rest(elements.iter().map(|element| (element, true)))?;
                    parser.pop_multiline();
                    let close =
                        parser.expect(TokenKind::BracketClose, "or `,` after the pattern")?;
                    Ok(Expr::Array(Box::new(ExprArray {
                        range: token.range.cover(close.range),
                        elements,
                        has_trailing_comma,
                    })))
                }
                TokenKind::BraceOpen => {
                    parser.push_multiline(true);
                    parser.advance();
                    let (entries, has_trailing_comma) =
                        parser.parse_list(TokenKind::BraceClose, Self::parse_pattern_entry)?;
                    check_rest(entries.iter().map(|entry| {
                        let is_rest = matches!(entry.key, Expr::PatternRest(_));
                        (&entry.key, is_rest || entry.value.is_some())
                    }))?;
                    parser.pop_multiline();
                    let close = parser.expect(TokenKind::BraceClose, "or `,` after the pattern")?;
                    Ok(Expr::Dictionary(Box::new(ExprDictionary {
                        range: token.range.cover(close.range),
                        style: DictionaryStyle::Colon,
                        entries,
                        has_trailing_comma,
                    })))
                }
                _ => parser.parse_expression("a pattern"),
            }
        })
    }

    fn parse_pattern_entry(&mut self) -> Result<DictionaryEntry> {
        if self.at(TokenKind::PeriodPeriod) {
            let range = self.advance().range;
            return Ok(DictionaryEntry {
                range,
                key: Expr::PatternRest(range),
                value: None,
            });
        }
        let key = self.parse_expression("a key or `}`")?;
        let mut range = key.range();
        let mut value = None;
        if self.eat(TokenKind::Colon) {
            let pattern = self.parse_pattern()?;
            if let Expr::PatternRest(range) = pattern {
                return Err(Box::new(ParseError::syntax(
                    "`..` cannot be a value in a pattern",
                    range,
                )));
            }
            range = range.cover(pattern.range());
            value = Some(pattern);
        }
        Ok(DictionaryEntry { range, key, value })
    }
}

/// Checks that nothing follows `..` in an array or dictionary pattern. Godot
/// makes an exception for dictionary keys without a value, so every pattern
/// comes with whether it's not allowed.
fn check_rest<'a>(patterns: impl Iterator<Item = (&'a Expr, bool)>) -> Result<()> {
    let mut rest = None;
    for (pattern, is_forbidden_after_rest) in patterns {
        if let Some(range) = rest
            && is_forbidden_after_rest
        {
            return Err(Box::new(ParseError::syntax(
                "`..` can only be the last pattern in an array or dictionary",
                range,
            )));
        }
        if let Expr::PatternRest(range) = pattern {
            rest = Some(*range);
        }
    }
    Ok(())
}

/// Whether a pattern has a `var name`.
pub(super) fn has_binding(pattern: &Expr) -> bool {
    match pattern {
        Expr::PatternBinding(_) => true,
        Expr::Array(node) => node.elements.iter().any(has_binding),
        Expr::Dictionary(node) => node
            .entries
            .iter()
            .filter_map(|entry| entry.value.as_ref())
            .any(has_binding),
        _ => false,
    }
}

pub(super) fn check_argument_count(
    call: &Expr,
    expected: std::ops::RangeInclusive<usize>,
    message: &'static str,
) -> Result<()> {
    match call {
        Expr::Call(call) if !expected.contains(&call.arguments.arguments.len()) => {
            Err(Box::new(ParseError::syntax(message, call.range)))
        }
        _ => Ok(()),
    }
}
