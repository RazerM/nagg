use nagg_ast::{
    AccessorKind, EnumElement, Expr, IfBranch, MatchBranch, MatchItem, Parameter, Parameters,
    Property, PropertyAccessor, PropertyDelegate, PropertyKind, Ranged, Stmt, StmtAnnotation,
    StmtClass, StmtClassName, StmtConst, StmtEnum, StmtExpr, StmtExtends, StmtFor, StmtFunction,
    StmtIf, StmtMatch, StmtReturn, StmtSignal, StmtVar, StmtWhile, Suite, Superclass, TextRange,
    TextSize, TokenKind,
};

use super::expression::{check_argument_count, has_binding};
use super::{Parser, Result};
use crate::error::ParseError;

/// Annotations that don't apply to a declaration and need a line of their own.
const STANDALONE_ANNOTATIONS: [&str; 5] = [
    "export_category",
    "export_group",
    "export_subgroup",
    "warning_ignore_start",
    "warning_ignore_restore",
];

impl Parser<'_> {
    /// Parses class members up to the end of the block or file. If the body is on
    /// the line of the header, it ends after one member and the next one belongs
    /// to the enclosing class.
    pub(super) fn parse_class_body(&mut self, is_multiline: bool) -> Result<Vec<Stmt>> {
        let mut body = Vec::new();
        let mut is_abstract = false;
        while !self.is_at_end() && !self.at(TokenKind::Dedent) {
            if !is_multiline {
                self.check_one_line_block()?;
                if self.at(TokenKind::Static) {
                    return Err(self.error(
                        "Godot ends the class after `static`; put the class body on its own lines",
                    ));
                }
            }
            let member = self.nested(Self::parse_class_member)?;
            let is_extends = matches!(member, Stmt::Extends(_));
            match &member {
                Stmt::Annotation(annotation) => {
                    match annotation.name.text(self.source) {
                        "abstract" => is_abstract = true,
                        // `@abstract` before these is for the script.
                        "tool" | "icon" | "static_unload" => is_abstract = false,
                        _ => {}
                    }
                }
                // These don't take annotations.
                Stmt::Pass(_) | Stmt::Expr(_) => {}
                Stmt::Function(function) => {
                    let message = match function.body {
                        Some(_) if is_abstract => "An abstract function cannot have a body",
                        None if !is_abstract => {
                            "Expected `:` and a body, or `@abstract` before the function"
                        }
                        _ => "",
                    };
                    if !message.is_empty() {
                        return Err(Box::new(ParseError::syntax(message, function.name.range)));
                    }
                    is_abstract = false;
                }
                _ => is_abstract = false,
            }
            body.push(member);
            if !is_multiline {
                if !is_extends {
                    break;
                }
                if self.previous.kind == TokenKind::Newline
                    && !self.is_at_end()
                    && !self.at(TokenKind::Dedent)
                {
                    return Err(self.error(
                        "Godot adds this to the class above; \
                         write `class Name extends Base: pass` instead",
                    ));
                }
            }
        }
        Ok(body)
    }

    /// Godot ends a block on one line after an annotation. What follows runs
    /// regardless of the header, although it looks like a part of the block.
    fn check_one_line_block(&self) -> Result<()> {
        if self.at(TokenKind::Annotation) {
            return Err(self.error(
                "Godot ends the block after an annotation; put the block on its own lines",
            ));
        }
        Ok(())
    }

    fn parse_class_member(&mut self) -> Result<Stmt> {
        let start = self.current.range.start();
        match self.current.kind {
            TokenKind::Annotation => Ok(Stmt::Annotation(self.parse_annotation()?)),
            TokenKind::Static => {
                self.advance();
                match self.current.kind {
                    TokenKind::Func => self.parse_function(start, true),
                    TokenKind::Var => self.parse_variable(start, true, true),
                    _ => Err(self.unexpected("`func` or `var` after `static`")),
                }
            }
            TokenKind::Var => self.parse_variable(start, false, true),
            TokenKind::Func => self.parse_function(start, false),
            TokenKind::Const => self.parse_constant(),
            TokenKind::Signal => self.parse_signal(),
            TokenKind::Enum => self.parse_enum(),
            TokenKind::Class => self.parse_class(),
            TokenKind::Extends => {
                self.advance();
                let superclass = self.parse_superclass()?;
                self.end_statement("`extends` statement")?;
                Ok(Stmt::Extends(StmtExtends {
                    range: TextRange::new(start, superclass.end()),
                    superclass,
                }))
            }
            TokenKind::ClassName => {
                self.advance();
                let name = self.expect_identifier("a name after `class_name`")?;
                let mut end = name.end();
                let mut superclass = None;
                if self.eat(TokenKind::Extends) {
                    let parsed = self.parse_superclass()?;
                    end = parsed.end();
                    superclass = Some(parsed);
                }
                self.end_statement("`class_name` statement")?;
                Ok(Stmt::ClassName(StmtClassName {
                    range: TextRange::new(start, end),
                    name,
                    superclass,
                }))
            }
            TokenKind::Pass => {
                let range = self.advance().range;
                self.end_statement("`pass` statement")?;
                Ok(Stmt::Pass(range))
            }
            // Standalone strings are allowed as docstrings.
            TokenKind::String if self.at_plain_string() => {
                let range = self.advance().range;
                let value = Expr::String(self.string(range));
                self.end_statement("string")?;
                Ok(Stmt::Expr(StmtExpr { range, value }))
            }
            TokenKind::Indent => Err(self.error("Unexpected indentation")),
            _ => Err(self.unexpected("a declaration in the class body")),
        }
    }

    pub(super) fn parse_annotation(&mut self) -> Result<StmtAnnotation> {
        let token = self.advance();
        let name = nagg_ast::Identifier {
            range: TextRange::new(token.range.start() + TextSize::new(1), token.range.end()),
        };
        let mut range = token.range;
        let mut arguments = None;
        if self.at(TokenKind::ParenOpen) {
            self.push_multiline(true);
            let open = self.advance();
            let parsed = self.finish_arguments(open.range)?;
            range = range.cover(parsed.range);
            arguments = Some(parsed);
        }
        if !self.eat(TokenKind::Newline)
            && !self.is_at_end()
            && STANDALONE_ANNOTATIONS.contains(&&self.source[name.range])
        {
            return Err(self.unexpected("a newline after a standalone annotation"));
        }
        // Godot doesn't allow a semicolon here, but gdtoolkit does.
        while self.eat(TokenKind::Semicolon) {}
        Ok(StmtAnnotation {
            range,
            name,
            arguments,
        })
    }

    fn parse_superclass(&mut self) -> Result<Superclass> {
        let start = self.current.range.start();
        let mut path = None;
        let mut names = Vec::new();
        if self.at_plain_string() {
            let range = self.advance().range;
            path = Some(self.string(range));
        } else {
            names.push(self.expect_identifier("a class name or path after `extends`")?);
        }
        while self.eat(TokenKind::Period) {
            names.push(self.expect_identifier("a class name after `.`")?);
        }
        Ok(Superclass {
            range: TextRange::new(start, self.previous.range.end()),
            path,
            names,
        })
    }

    fn parse_class(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let name = self.expect_identifier("a name after `class`")?;
        let superclass = if self.eat(TokenKind::Extends) {
            Some(self.parse_superclass()?)
        } else {
            None
        };
        let header_end = self
            .expect(TokenKind::Colon, "after the class name")?
            .range
            .end();
        let is_multiline = self.eat(TokenKind::Newline);
        if is_multiline && !self.eat(TokenKind::Indent) {
            return Err(self.unexpected("an indented block after the class header"));
        }
        let body = self.parse_class_body(is_multiline)?;
        if body.is_empty() {
            return Err(self.unexpected("a declaration in the class body"));
        }
        if is_multiline {
            self.expect_dedent("the class body")?;
        }
        let body = suite(body);
        Ok(Stmt::Class(StmtClass {
            range: TextRange::new(start, body.end()),
            name,
            superclass,
            header_end,
            body,
        }))
    }

    fn parse_function(&mut self, start: TextSize, is_static: bool) -> Result<Stmt> {
        self.advance();
        let name = self.expect_identifier("a name after `func`")?;
        self.push_multiline(true);
        let open = self.expect(TokenKind::ParenOpen, "after the function name")?;
        let parameters = self.finish_parameters(open.range, true)?;
        let returns = self.parse_return_type()?;
        let mut header_end = returns.map_or(parameters.end(), |returns| returns.end());
        let mut body = None;
        if self.eat(TokenKind::Colon) {
            header_end = self.previous.range.end();
            body = Some(self.parse_suite("the function header", false)?);
        } else {
            self.end_statement("function declaration")?;
        }
        Ok(Stmt::Function(Box::new(StmtFunction {
            range: TextRange::new(start, body.as_ref().map_or(header_end, Ranged::end)),
            is_static,
            name,
            parameters,
            returns,
            header_end,
            body,
        })))
    }

    pub(super) fn finish_parameters(
        &mut self,
        open: TextRange,
        allows_defaults: bool,
    ) -> Result<Parameters> {
        let mut has_default = false;
        let mut has_rest = false;
        let (parameters, has_trailing_comma) =
            self.parse_list(TokenKind::ParenClose, |parser| {
                let start = parser.current.range.start();
                if has_rest {
                    return Err(parser.error("Cannot have parameters after the rest parameter"));
                }
                let is_rest = allows_defaults && parser.eat(TokenKind::Ellipsis);
                let name = if parser.at(TokenKind::Underscore) {
                    return Err(parser.error("`_` cannot be used as a parameter name"));
                } else {
                    parser.expect_identifier("a parameter name or `)`")?
                };
                let annotation = parser.parse_type_annotation()?;
                let mut default = None;
                if parser.at(TokenKind::Equal) {
                    if is_rest {
                        return Err(parser.error("The rest parameter cannot have a default value"));
                    }
                    if !allows_defaults {
                        return Err(parser.error("Signal parameters cannot have a default value"));
                    }
                    parser.advance();
                    default = Some(parser.parse_expression("a default value after `=`")?);
                    has_default = true;
                } else if has_default && !is_rest {
                    return Err(Box::new(ParseError::syntax(
                        "Cannot have mandatory parameters after optional parameters",
                        name.range,
                    )));
                }
                if is_rest && let Some(nagg_ast::TypeAnnotation::Explicit(hint)) = annotation {
                    let name: String = parser.source[hint.range]
                        .lines()
                        .filter_map(|line| line.split('#').next())
                        .flat_map(str::chars)
                        .filter(|character| !character.is_whitespace() && *character != '\\')
                        .collect();
                    if !matches!(name.as_str(), "Array" | "Array[Variant]") {
                        return Err(Box::new(ParseError::syntax(
                            "The type of the rest parameter has to be `Array`",
                            hint.range,
                        )));
                    }
                }
                has_rest = is_rest;
                let end = default
                    .as_ref()
                    .map_or(parser.previous.range.end(), Ranged::end);
                Ok(Parameter {
                    range: TextRange::new(start, end),
                    is_rest,
                    name,
                    annotation,
                    default,
                })
            })?;
        self.pop_multiline();
        let close = self.expect(TokenKind::ParenClose, "or `,` after the parameter")?;
        Ok(Parameters {
            range: open.cover(close.range),
            parameters,
            has_trailing_comma,
        })
    }

    fn parse_variable(
        &mut self,
        start: TextSize,
        is_static: bool,
        allows_property: bool,
    ) -> Result<Stmt> {
        self.advance();
        let name = self.expect_identifier("a name after `var`")?;
        let mut end = name.end();
        let mut annotation = None;
        let mut value = None;
        let mut property = None;

        // The first `:` starts a type or, without a type, the property.
        let mut is_property = false;
        if self.eat(TokenKind::Colon) {
            is_property = allows_property && self.at_property();
            if self.at(TokenKind::Equal) {
                annotation = Some(nagg_ast::TypeAnnotation::Inferred);
            } else if !is_property {
                let type_hint = self.parse_type("a type after `:`")?;
                end = type_hint.end();
                annotation = Some(nagg_ast::TypeAnnotation::Explicit(type_hint));
            }
        }
        if !is_property {
            if self.eat(TokenKind::Equal) {
                let parsed = self.parse_expression("an initial value after `=`")?;
                end = parsed.end();
                value = Some(parsed);
            }
            if allows_property && self.eat(TokenKind::Colon) {
                self.lambda_ended = false;
                is_property = true;
            }
        }
        if is_property {
            let parsed = self.parse_property()?;
            end = parsed.end();
            property = Some(parsed);
        } else {
            self.end_statement("variable declaration")?;
        }
        Ok(Stmt::Var(Box::new(StmtVar {
            range: TextRange::new(start, end),
            is_static,
            name,
            annotation,
            value,
            property,
        })))
    }

    /// Whether the `:` before the current token starts a property.
    fn at_property(&self) -> bool {
        self.at(TokenKind::Newline)
            || (self.at(TokenKind::Identifier)
                && matches!(&self.source[self.current.range], "get" | "set"))
    }

    fn parse_accessor_kind(&mut self) -> Result<AccessorKind> {
        let kind = match &self.source[self.current.range] {
            "get" => AccessorKind::Get,
            "set" => AccessorKind::Set,
            _ => return Err(self.unexpected("`get` or `set`")),
        };
        self.advance();
        Ok(kind)
    }

    fn parse_property(&mut self) -> Result<Property> {
        let is_block = self.eat(TokenKind::Newline);
        if is_block && !self.eat(TokenKind::Indent) {
            return Err(self.unexpected("an indented block for the property"));
        }
        let start = self.current.range.start();
        let mut previous_kind = None;
        let mut check_repeated = |parser: &Self, kind: AccessorKind| {
            if previous_kind.replace(kind) == Some(kind) {
                return Err(Box::new(ParseError::syntax(
                    match kind {
                        AccessorKind::Get => "A property can only have one getter",
                        AccessorKind::Set => "A property can only have one setter",
                    },
                    parser.previous.range,
                )));
            }
            Ok(())
        };

        let kind = self.parse_accessor_kind()?;
        check_repeated(self, kind)?;
        let property_kind = if self.at(TokenKind::Equal) {
            let mut delegates = vec![self.finish_property_delegate(kind)?];
            if self.eat(TokenKind::Comma) {
                if is_block {
                    self.eat(TokenKind::Newline);
                }
                let kind = self.parse_accessor_kind()?;
                check_repeated(self, kind)?;
                delegates.push(self.finish_property_delegate(kind)?);
            }
            self.end_statement("property declaration")?;
            PropertyKind::Delegates {
                is_inline: !is_block,
                delegates,
            }
        } else {
            if !is_block {
                return Err(self.error(
                    "A property with `get:` or `set:` bodies must be in an indented block",
                ));
            }
            let mut accessors = vec![self.finish_property_accessor(kind)?];
            if self.at(TokenKind::Identifier) {
                let kind = self.parse_accessor_kind()?;
                check_repeated(self, kind)?;
                accessors.push(self.finish_property_accessor(kind)?);
            }
            PropertyKind::Accessors(accessors)
        };
        if is_block {
            self.expect_dedent("the property")?;
        }
        let end = match &property_kind {
            PropertyKind::Delegates { delegates, .. } => delegates.last().map(Ranged::end),
            PropertyKind::Accessors(accessors) => accessors.last().map(Ranged::end),
        };
        Ok(Property {
            range: TextRange::new(start, end.unwrap_or(start)),
            kind: property_kind,
        })
    }

    fn finish_property_delegate(&mut self, kind: AccessorKind) -> Result<PropertyDelegate> {
        let start = self.previous.range.start();
        self.expect(TokenKind::Equal, "after `get` or `set`")?;
        let function = self.expect_identifier("a function name after `=`")?;
        Ok(PropertyDelegate {
            range: TextRange::new(start, function.end()),
            kind,
            function,
        })
    }

    fn finish_property_accessor(&mut self, kind: AccessorKind) -> Result<PropertyAccessor> {
        let start = self.previous.range.start();
        let mut parameter = None;
        let mut has_parentheses = false;
        match kind {
            AccessorKind::Set => {
                self.expect(TokenKind::ParenOpen, "after `set`")?;
                parameter = Some(self.expect_identifier("a parameter name after `(`")?);
                self.expect(TokenKind::ParenClose, "after the parameter name")?;
            }
            AccessorKind::Get => {
                if self.eat(TokenKind::ParenOpen) {
                    self.expect(TokenKind::ParenClose, "after `get(`")?;
                    has_parentheses = true;
                }
            }
        }
        let header_end = self
            .expect(TokenKind::Colon, "after the accessor header")?
            .range
            .end();
        let body = self.parse_suite("the accessor header", false)?;
        Ok(PropertyAccessor {
            range: TextRange::new(start, body.end()),
            kind,
            parameter,
            has_parentheses,
            header_end,
            body,
        })
    }

    fn parse_constant(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let name = self.expect_identifier("a name after `const`")?;
        let annotation = self.parse_type_annotation()?;
        self.expect(TokenKind::Equal, "and a value after the constant's name")?;
        let value = self.parse_expression("a value after `=`")?;
        self.end_statement("constant declaration")?;
        Ok(Stmt::Const(Box::new(StmtConst {
            range: TextRange::new(start, value.end()),
            name,
            annotation,
            value,
        })))
    }

    fn parse_signal(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let name = self.expect_identifier("a name after `signal`")?;
        let mut end = name.end();
        let mut parameters = None;
        if self.at(TokenKind::ParenOpen) {
            self.push_multiline(true);
            let open = self.advance();
            let parsed = self.finish_parameters(open.range, false)?;
            end = parsed.end();
            parameters = Some(parsed);
        }
        self.end_statement("signal declaration")?;
        Ok(Stmt::Signal(StmtSignal {
            range: TextRange::new(start, end),
            name,
            parameters,
        }))
    }

    fn parse_enum(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let name = self.eat_identifier();
        self.push_multiline(true);
        let open = self.expect(TokenKind::BraceOpen, "after `enum`")?;
        let (elements, has_trailing_comma) = self.parse_list(TokenKind::BraceClose, |parser| {
            let name = parser.expect_identifier("a name or `}`")?;
            let mut range = name.range;
            let mut value = None;
            if parser.eat(TokenKind::Equal) {
                let parsed = parser.parse_expression("a value after `=`")?;
                range = range.cover(parsed.range());
                value = Some(parsed);
            }
            Ok(EnumElement { range, name, value })
        })?;
        self.pop_multiline();
        let close = self.expect(TokenKind::BraceClose, "or `,` after the enum element")?;
        self.end_statement("enum")?;
        Ok(Stmt::Enum(StmtEnum {
            range: TextRange::new(start, close.range.end()),
            name,
            body_range: open.range.cover(close.range),
            elements,
            has_trailing_comma,
        }))
    }

    fn expect_dedent(&mut self, description: &str) -> Result<()> {
        if self.eat(TokenKind::Dedent) {
            return Ok(());
        }
        if self.at(TokenKind::Indent) {
            return Err(self.error("Unexpected indentation"));
        }
        Err(self.unexpected(&format!("an unindent at the end of {description}")))
    }

    /// Parses the statements after a header's `:`, either on the same line or
    /// as an indented block.
    pub(super) fn parse_suite(&mut self, header: &str, is_lambda: bool) -> Result<Suite> {
        let is_block = self.eat(TokenKind::Newline);
        if is_block && !self.eat(TokenKind::Indent) {
            return Err(self.unexpected(&format!("an indented block after {header}")));
        }
        let mut body = Vec::new();
        loop {
            if self.is_at_end()
                || (!is_block
                    && self.previous.kind == TokenKind::Semicolon
                    && self.at(TokenKind::Newline))
            {
                break;
            }
            if !is_block {
                self.check_one_line_block()?;
            }
            body.extend(self.nested(Self::parse_statement)?);
            let continues_on_line = self.previous.kind == TokenKind::Semicolon;
            if !(is_block || continues_on_line) || self.at(TokenKind::Dedent) || self.lambda_ended {
                break;
            }
        }
        if is_block {
            if self.lambda_ended {
                self.eat(TokenKind::Dedent);
            } else {
                self.expect_dedent("the block")?;
            }
        } else if self.previous.kind == TokenKind::Semicolon {
            self.expect(TokenKind::Newline, "after `;`")?;
        }
        // Only possible in a lambda, where a bracket or comma can follow.
        if body.is_empty() {
            return Err(self.unexpected(&format!("a statement after {header}")));
        }
        if is_lambda {
            self.lambda_ended = true;
        }
        Ok(suite(body))
    }

    /// Parses a statement in a function. Returns `None` if there isn't one
    /// because a lambda ends here.
    fn parse_statement(&mut self) -> Result<Option<Stmt>> {
        let start = self.current.range.start();
        let statement = match self.current.kind {
            TokenKind::Annotation => Stmt::Annotation(self.parse_annotation()?),
            TokenKind::Pass => {
                let range = self.advance().range;
                self.end_statement("`pass` statement")?;
                Stmt::Pass(range)
            }
            TokenKind::Break => {
                let range = self.advance().range;
                self.end_statement("`break` statement")?;
                Stmt::Break(range)
            }
            TokenKind::Continue => {
                let range = self.advance().range;
                self.end_statement("`continue` statement")?;
                Stmt::Continue(range)
            }
            TokenKind::Breakpoint => {
                let range = self.advance().range;
                self.end_statement("`breakpoint` statement")?;
                Stmt::Breakpoint(range)
            }
            TokenKind::Var => self.parse_variable(start, false, false)?,
            TokenKind::Const => self.parse_constant()?,
            TokenKind::If => self.parse_if()?,
            TokenKind::For => self.parse_for()?,
            TokenKind::While => self.parse_while()?,
            TokenKind::Match => self.parse_match()?,
            TokenKind::Return => {
                let mut range = self.advance().range;
                let mut value = None;
                if !self.current.kind.is_statement_end() {
                    value = self.try_parse_expression()?;
                }
                if let Some(value) = &value {
                    range = range.cover(value.range());
                }
                self.end_statement("`return` statement")?;
                Stmt::Return(StmtReturn { range, value })
            }
            TokenKind::Assert => {
                let callee = Expr::Name(nagg_ast::Identifier {
                    range: self.advance().range,
                });
                let value = self.parse_keyword_call(callee)?;
                check_argument_count(
                    &value,
                    1..=2,
                    "`assert` takes a condition and an optional message",
                )?;
                self.end_statement("`assert` statement")?;
                Stmt::Expr(StmtExpr {
                    range: value.range(),
                    value,
                })
            }
            TokenKind::Indent if !self.in_lambda => {
                return Err(self.error("Unexpected indentation"));
            }
            _ => {
                let Some(value) = self.try_parse_expression_statement()? else {
                    if self.in_lambda {
                        // This may be the rest of the expression around the
                        // lambda.
                        self.lambda_ended = true;
                        return Ok(None);
                    }
                    return Err(self.unexpected("a statement"));
                };
                if let Expr::Lambda(lambda) = value.without_parentheses() {
                    return Err(Box::new(ParseError::syntax(
                        "A lambda that isn't assigned or passed on can't be called",
                        lambda.range,
                    )));
                }
                self.end_statement("expression")?;
                Stmt::Expr(StmtExpr {
                    range: value.range(),
                    value,
                })
            }
        };
        Ok(Some(statement))
    }

    fn finish_header(&mut self, description: &str) -> Result<TextSize> {
        Ok(self.expect(TokenKind::Colon, description)?.range.end())
    }

    fn parse_if(&mut self) -> Result<Stmt> {
        let mut branches = Vec::new();
        loop {
            let start = self.advance();
            let test = if start.kind == TokenKind::Else {
                None
            } else {
                Some(self.parse_expression(&format!("a condition after `{}`", start.kind.name()))?)
            };
            let header_end = self.finish_header(if test.is_some() {
                "after the condition"
            } else {
                "after `else`"
            })?;
            let body = self.parse_suite(&format!("`{}`", start.kind.name()), false)?;
            branches.push(IfBranch {
                range: TextRange::new(start.range.start(), body.end()),
                test,
                header_end,
                body,
            });
            if start.kind == TokenKind::Else
                || !matches!(self.current.kind, TokenKind::Elif | TokenKind::Else)
            {
                break;
            }
        }
        Ok(Stmt::If(StmtIf {
            range: covering_range(&branches),
            branches,
        }))
    }

    fn parse_while(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let test = self.parse_expression("a condition after `while`")?;
        let header_end = self.finish_header("after the condition")?;
        let body = self.parse_suite("`while`", false)?;
        Ok(Stmt::While(StmtWhile {
            range: TextRange::new(start, body.end()),
            test,
            header_end,
            body,
        }))
    }

    fn parse_for(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let variable = self.expect_identifier("a loop variable after `for`")?;
        let type_hint = if self.eat(TokenKind::Colon) {
            Some(self.parse_type("a type after `:`")?)
        } else {
            None
        };
        self.expect(TokenKind::In, "after the loop variable")?;
        let iterable = self.parse_expression("an iterable after `in`")?;
        let header_end = self.finish_header("after the iterable")?;
        let body = self.parse_suite("`for`", false)?;
        Ok(Stmt::For(StmtFor {
            range: TextRange::new(start, body.end()),
            variable,
            type_hint,
            iterable,
            header_end,
            body,
        }))
    }

    /// Unlike other blocks, a `match` body only ends with an unindent. A lambda
    /// that ends in a `match` therefore can't have a bracket or comma right
    /// after its last statement.
    fn parse_match(&mut self) -> Result<Stmt> {
        let start = self.advance().range.start();
        let subject = self.parse_expression("an expression after `match`")?;
        let header_end = self.finish_header("after the matched expression")?;
        if !self.eat(TokenKind::Newline) || !self.eat(TokenKind::Indent) {
            return Err(self.unexpected("an indented block after `match`"));
        }
        let mut body = Vec::new();
        while !self.at(TokenKind::Dedent) && !self.is_at_end() {
            match self.current.kind {
                TokenKind::Pass => {
                    body.push(MatchItem::Pass(self.advance().range));
                    self.expect(TokenKind::Newline, "after `pass`")?;
                }
                TokenKind::Annotation => {
                    body.push(MatchItem::Annotation(self.parse_annotation()?));
                }
                _ => body.push(MatchItem::Branch(self.parse_match_branch()?)),
            }
        }
        if body.is_empty() {
            return Err(self.unexpected("a pattern"));
        }
        self.expect_dedent("the `match` block")?;
        Ok(Stmt::Match(StmtMatch {
            range: TextRange::new(start, body.last().map_or(header_end, Ranged::end)),
            subject,
            header_end,
            body,
        }))
    }

    fn parse_match_branch(&mut self) -> Result<MatchBranch> {
        let mut patterns = Vec::new();
        loop {
            patterns.push(self.parse_pattern()?);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        for pattern in &patterns {
            let message = match pattern {
                Expr::PatternRest(_) => "`..` can only be in an array or dictionary pattern",
                _ if patterns.len() > 1 && has_binding(pattern) => {
                    "`var` cannot be used with several patterns"
                }
                _ => continue,
            };
            return Err(Box::new(ParseError::syntax(message, pattern.range())));
        }
        let start = patterns[0].start();
        let guard = if self.eat(TokenKind::When) {
            Some(self.parse_expression("a condition after `when`")?)
        } else {
            None
        };
        let header_end = self.finish_header("after the pattern")?;
        let body = self.parse_suite("the pattern", false)?;
        Ok(MatchBranch {
            range: TextRange::new(start, body.end()),
            patterns,
            guard,
            header_end,
            body,
        })
    }
}

fn suite(body: Vec<Stmt>) -> Suite {
    Suite {
        range: covering_range(&body),
        body,
    }
}

fn covering_range<T: Ranged>(nodes: &[T]) -> TextRange {
    match (nodes.first(), nodes.last()) {
        (Some(first), Some(last)) => TextRange::new(first.start(), last.end()),
        _ => TextRange::default(),
    }
}
