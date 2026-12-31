use nagg_ast::{
    DictionaryEntry, DictionaryStyle, EnumElement, Expr, ExprLambda, ExprString, NodePathPart,
    Operator, OperatorKind, Parameter, Parameters, Ranged, Stmt, TextRange, TextSize, TokenKind,
    TypeAnnotation, TypeHint, can_have_sign,
};

use crate::block::{BlockItem, BlockScope};
use crate::formatter::{Formatter, Suffix};
use crate::links::{contains_lambda, is_attribute_chain};
use crate::list::{Brackets, last_character};
use crate::number::normalize_number;
use crate::string::normalize_string;

/// An operand of a chain, after the operator that joins it to the previous one.
struct ChainOperand<'a> {
    /// Empty for the first operand.
    operator: &'static str,
    operand: Operand<'a>,
}

#[derive(Clone, Copy)]
enum Operand<'a> {
    Expression(&'a Expr),
    Type(TypeHint),
}

impl Formatter<'_> {
    /// Writes an expression in a place that delimits it, where parentheses
    /// around it are redundant.
    pub(crate) fn standalone_expression(&mut self, expression: &Expr, suffix: Suffix) {
        let inner = expression.without_parentheses();
        if self.in_pattern || std::ptr::eq(inner, expression) {
            self.expression(expression, suffix);
            return;
        }
        // Comments next to the parentheses need the lines that come with them.
        let range = expression.range();
        if !self.is_flat()
            && !matches!(inner, Expr::Lambda(_))
            && self.has_comments_around(inner, range)
        {
            self.token(range.start(), "(");
            self.enclosed_expression(inner, range, suffix);
            self.token(last_character(range), ")");
            return;
        }
        self.expression(inner, suffix);
    }

    /// Writes an expression that code follows without brackets in between, like
    /// the condition of an `if`.
    ///
    /// The body of a lambda takes up the rest of its last line, so a lambda
    /// needs parentheses to have more than one line here.
    pub(crate) fn header_expression(&mut self, expression: &Expr) {
        let mut inner = expression.without_parentheses();
        while let Expr::Unary(unary) = inner {
            inner = &unary.operand;
        }
        if !matches!(inner, Expr::Lambda(_)) {
            self.standalone_expression(expression, Suffix::of_width(1));
        } else if matches!(expression, Expr::Paren(_)) {
            self.expression(expression, Suffix::of_width(1));
        } else if !self.try_forced_flat(expression.range(), |formatter| {
            formatter.expression(expression, Suffix::default());
        }) {
            self.token(expression.start(), "(");
            self.expression(expression, Suffix::of_width(2));
            self.token(expression.end(), ")");
        }
    }

    /// Whether there are comments on lines of their own between the brackets at
    /// the ends of `range` and the expression inside.
    fn has_comments_around(&self, expression: &Expr, range: TextRange) -> bool {
        self.comments
            .has_own_line_in(TextRange::new(range.start(), expression.start()))
            || self
                .comments
                .has_own_line_in(TextRange::new(expression.end(), range.end()))
    }

    /// Writes an expression between an opening bracket, which is written
    /// already, and the closing bracket. `range` includes both.
    pub(crate) fn enclosed_expression(
        &mut self,
        expression: &Expr,
        range: TextRange,
        suffix: Suffix,
    ) {
        let has_comments = !self.is_flat() && self.has_comments_around(expression, range);
        if has_comments && let Expr::Lambda(lambda) = expression {
            let checkpoint = self.checkpoint();
            self.lambda(lambda, Suffix::of_width(suffix.width + 1));
            if self.is_after_lambda() {
                // The closing bracket goes on the last line of the lambda, so
                // comments between the two end up below both.
                let first_comment = self.comments.first_after(expression.end());
                self.output.align_lambda_comments(first_comment, self.level);
                return;
            }
            self.restore(checkpoint);
        }
        if has_comments && !splits_in_parentheses(expression) {
            self.indented(|formatter| {
                formatter.break_line();
                formatter.expression(expression, Suffix::default());
            });
            self.break_line();
            return;
        }
        self.expression(
            expression,
            Suffix {
                width: suffix.width + 1,
                is_enclosed: true,
                split: has_comments.then_some(range),
                is_bare_statement: false,
            },
        );
    }

    pub(crate) fn expression(&mut self, expression: &Expr, suffix: Suffix) {
        if self.has_failed() {
            return;
        }
        match expression {
            Expr::Name(name) => self.source_token(name.range),
            Expr::Number(range) => {
                self.token(range.start(), &normalize_number(&self.source[*range]));
            }
            Expr::String(string) => self.string(string),
            Expr::GetNode(node) => {
                for part in &node.parts {
                    match part {
                        NodePathPart::Token(range) => self.source_token(*range),
                        NodePathPart::String(string) => self.string(string),
                    }
                }
            }
            Expr::Paren(paren) => {
                let inner = if self.in_pattern {
                    &paren.expression
                } else {
                    paren.expression.without_parentheses()
                };
                self.token(paren.range.start(), "(");
                self.enclosed_expression(inner, paren.range, suffix);
                self.token(last_character(paren.range), ")");
            }
            Expr::Array(array) => {
                self.list(
                    Brackets::square(array.range, array.has_trailing_comma),
                    &array.elements,
                    suffix,
                    Self::standalone_expression,
                );
            }
            Expr::Dictionary(dictionary) => {
                self.list(
                    Brackets::braces(dictionary.range, dictionary.has_trailing_comma),
                    &dictionary.entries,
                    suffix,
                    |formatter, entry, suffix| {
                        formatter.dictionary_entry(entry, dictionary.style, suffix);
                    },
                );
            }
            Expr::Call(call) if !matches!(call.callee, Expr::Attribute(_)) => {
                self.forced_flat(&call.callee);
                self.arguments(&call.arguments, suffix);
            }
            Expr::Call(_) | Expr::Attribute(_) | Expr::Subscript(_) => {
                self.link_chain(expression, suffix);
            }
            Expr::Unary(unary) => {
                self.token(unary.operator.range.start(), unary.operator.kind.as_str());
                // Without a space, a sign would become part of the number.
                let is_sign_before_number = unary.operator.kind.is_sign()
                    && self.source[unary.operand.range()]
                        .starts_with(|first: char| first.is_ascii_digit())
                    && !matches!(unary.operand, Expr::Number(range) if can_have_sign(&self.source[range]));
                if is_sign_before_number
                    || unary.operator.kind == OperatorKind::Token(TokenKind::Not)
                {
                    self.write(" ");
                }
                self.expression(&unary.operand, suffix);
            }
            Expr::Await(await_expression) => {
                self.token(await_expression.range.start(), "await ");
                self.expression(&await_expression.value, suffix);
            }
            Expr::Binary(binary) => {
                let mut operands = Vec::with_capacity(binary.rest.len() + 1);
                operands.push(ChainOperand {
                    operator: "",
                    operand: Operand::Expression(&binary.first),
                });
                for (operator, operand) in &binary.rest {
                    operands.push(ChainOperand {
                        operator: operator.kind.as_str(),
                        operand: Operand::Expression(operand),
                    });
                }
                self.operator_chain(binary.range, &operands, suffix);
            }
            Expr::TypeTest(type_test) => {
                let mut operands = vec![ChainOperand {
                    operator: "",
                    operand: Operand::Expression(&type_test.value),
                }];
                operands.extend(type_test.tests.iter().map(|test| ChainOperand {
                    operator: if test.is_negated { "is not" } else { "is" },
                    operand: Operand::Type(test.type_hint),
                }));
                self.operator_chain(type_test.range, &operands, suffix);
            }
            Expr::Cast(cast) => {
                let mut operands = vec![ChainOperand {
                    operator: "",
                    operand: Operand::Expression(&cast.value),
                }];
                operands.extend(cast.types.iter().map(|type_hint| ChainOperand {
                    operator: "as",
                    operand: Operand::Type(*type_hint),
                }));
                self.operator_chain(cast.range, &operands, suffix);
            }
            Expr::Ternary(ternary) => {
                let operands = [
                    ("", &ternary.body),
                    ("if", &ternary.test),
                    ("else", &ternary.orelse),
                ]
                .map(|(operator, operand)| ChainOperand {
                    operator,
                    operand: Operand::Expression(operand),
                });
                self.operator_chain(ternary.range, &operands, suffix);
            }
            Expr::Lambda(lambda) => self.lambda(lambda, suffix),
            Expr::Assignment(assignment) => {
                self.forced_flat(&assignment.target);
                self.assignment_operator(assignment.operator);
                self.expression(&assignment.value, suffix);
            }
            Expr::PatternBinding(binding) => {
                self.token(binding.range.start(), "var ");
                self.source_token(binding.name.range);
            }
            Expr::PatternRest(range) => self.token(range.start(), ".."),
            Expr::PatternWildcard(range) => self.token(range.start(), "_"),
        }
    }

    fn assignment_operator(&mut self, operator: Operator) {
        self.write(" ");
        self.token(operator.range.start(), operator.kind.as_str());
        self.write(" ");
    }

    pub(crate) fn string(&mut self, string: &ExprString) {
        let text = &self.source[string.range];
        if text.contains('\n') {
            self.multiline_string(string.range);
        } else {
            self.token(string.range.start(), &normalize_string(text));
        }
    }

    /// Writes a type the way it is in the source, but always on one line.
    pub(crate) fn type_hint(&mut self, type_hint: TypeHint) {
        let text = &self.source[type_hint.range];
        if text.contains(['\n', '\\', '#']) {
            let text: String = text
                .lines()
                .flat_map(|line| {
                    line.split('#')
                        .next()
                        .unwrap_or_default()
                        .split_whitespace()
                })
                .map(|word| word.trim_end_matches('\\'))
                .collect();
            self.token(type_hint.range.start(), &text.replace(',', ", "));
        } else {
            self.token(type_hint.range.start(), text);
        }
    }

    pub(crate) fn return_type(&mut self, returns: Option<TypeHint>) {
        if let Some(type_hint) = returns {
            self.write(" -> ");
            self.type_hint(type_hint);
        }
    }

    pub(crate) fn return_type_width(&self, returns: Option<TypeHint>) -> usize {
        returns.map_or(0, |type_hint| {
            " -> ".len() + self.source_width(type_hint.range)
        })
    }

    /// `: Type`, `: Type =`, ` :=` or ` =`, up to where the value starts.
    pub(crate) fn type_and_equal(&mut self, annotation: Option<TypeAnnotation>, has_value: bool) {
        match annotation {
            Some(TypeAnnotation::Explicit(type_hint)) => {
                self.write(": ");
                self.type_hint(type_hint);
                if has_value {
                    self.write(" = ");
                }
            }
            Some(TypeAnnotation::Inferred) => self.write(" := "),
            None if has_value => self.write(" = "),
            None => {}
        }
    }

    fn dictionary_entry(
        &mut self,
        entry: &DictionaryEntry,
        style: DictionaryStyle,
        suffix: Suffix,
    ) {
        let Some(value) = &entry.value else {
            self.expression(&entry.key, suffix);
            return;
        };
        let (separator, separator_width) = match style {
            DictionaryStyle::Colon => (":", 1),
            DictionaryStyle::Equal => (" =", 2),
        };
        let write_flat = |formatter: &mut Self| {
            formatter.standalone_expression(&entry.key, Suffix::default());
            formatter.write(separator);
            formatter.write(" ");
            formatter.standalone_expression(value, Suffix::default());
        };
        if self.is_flat() {
            write_flat(self);
        } else if !self.try_flat(entry.range, suffix.width, write_flat) {
            self.standalone_expression(&entry.key, Suffix::of_width(separator_width));
            self.write(separator);
            if self.has_comments_before_value(entry, value) {
                self.break_line();
            } else {
                self.write(" ");
            }
            self.standalone_expression(value, suffix);
        }
    }

    /// Whether there are comments between the key and the value. When redundant
    /// parentheses around the value will be dropped, comments after the opening
    /// parenthesis count too.
    fn has_comments_before_value(&self, entry: &DictionaryEntry, value: &Expr) -> bool {
        let inner = if self.in_pattern {
            value
        } else {
            value.without_parentheses()
        };
        let start = if self.has_comments_around(inner, value.range()) {
            value.start()
        } else {
            inner.start()
        };
        self.comments
            .has_any_in(TextRange::new(entry.key.end(), start))
    }

    pub(crate) fn arguments(&mut self, arguments: &nagg_ast::Arguments, suffix: Suffix) {
        if arguments.arguments.is_empty() && !self.comments.has_own_line_in(arguments.range) {
            self.token(arguments.range.start(), "(");
            self.token(last_character(arguments.range), ")");
            return;
        }
        self.list(
            Brackets::parentheses(arguments.range, arguments.has_trailing_comma),
            &arguments.arguments,
            suffix,
            Self::standalone_expression,
        );
    }

    pub(crate) fn parameters(&mut self, parameters: &Parameters, suffix: Suffix) {
        self.list(
            Brackets::parentheses(parameters.range, parameters.has_trailing_comma),
            &parameters.parameters,
            suffix,
            Self::parameter,
        );
    }

    fn parameter(&mut self, parameter: &Parameter, suffix: Suffix) {
        if parameter.is_rest {
            self.token(parameter.range.start(), "...");
        }
        self.source_token(parameter.name.range);
        self.type_and_equal(parameter.annotation, parameter.default.is_some());
        if let Some(default) = &parameter.default {
            self.standalone_expression(default, suffix);
        }
    }

    pub(crate) fn enum_element(&mut self, element: &EnumElement, suffix: Suffix) {
        self.source_token(element.name.range);
        if let Some(value) = &element.value {
            self.write(" = ");
            self.standalone_expression(value, suffix);
        }
    }

    /// Writes operands on one line if they fit. If not, they go on an indented
    /// line of their own in parentheses, or on one line each if that is too
    /// long too.
    fn operator_chain(&mut self, range: TextRange, operands: &[ChainOperand], suffix: Suffix) {
        let write_flat = |formatter: &mut Self| {
            for (index, operand) in operands.iter().enumerate() {
                if index > 0 {
                    formatter.write(" ");
                }
                formatter.chain_operand(operand, Suffix::default());
            }
        };
        if self.is_flat() {
            write_flat(self);
        } else if suffix.split.is_some() || !self.try_flat(range, suffix.width, write_flat) {
            self.in_parentheses(range, suffix, |formatter, width| {
                if formatter.try_flat(suffix.split.unwrap_or(range), width, write_flat) {
                    return;
                }
                for (index, operand) in operands.iter().enumerate() {
                    if index > 0 {
                        formatter.break_line();
                    }
                    let is_last = index + 1 == operands.len();
                    let suffix = Suffix::of_width(if is_last { width } else { 0 });
                    formatter.chain_operand(operand, suffix);
                }
            });
        }
    }

    fn chain_operand(&mut self, operand: &ChainOperand, suffix: Suffix) {
        if !operand.operator.is_empty() {
            self.write(operand.operator);
            self.write(" ");
        }
        match operand.operand {
            Operand::Expression(expression) => self.expression(expression, suffix),
            Operand::Type(type_hint) => self.type_hint(type_hint),
        }
    }

    /// Uses the enclosing brackets for line breaks or adds parentheses if needed.
    /// The width passed to `write_contents` reserves space on the last line
    /// for any suffix, such as a trailing comma.
    pub(crate) fn in_parentheses(
        &mut self,
        range: TextRange,
        suffix: Suffix,
        write_contents: impl FnOnce(&mut Self, usize),
    ) {
        if suffix.is_enclosed && self.output.is_at_line_start() {
            write_contents(self, suffix.width);
            return;
        }
        let is_enclosed =
            suffix.is_enclosed && self.output.current_line_ends_with_opening_bracket();
        if !is_enclosed {
            self.token(range.start(), "(");
        }
        self.indented(|formatter| {
            formatter.break_line();
            write_contents(formatter, 0);
        });
        // The closing bracket ends a lambda if it is on the lambda's last line.
        if self.can_break_line() {
            self.break_line();
            if !is_enclosed {
                self.output.mark_added_parenthesis();
            }
        }
        if !is_enclosed {
            // A comment can start right at the end.
            self.token(last_character(range), ")");
        }
    }

    fn lambda(&mut self, lambda: &ExprLambda, suffix: Suffix) {
        if self.is_flat() {
            self.flat_lambda(lambda);
            return;
        }
        if self.try_flat(lambda.range, suffix.width, |formatter| {
            formatter.flat_lambda(lambda);
        }) {
            return;
        }

        self.lambda_header(lambda);
        let items: Vec<BlockItem> = lambda.body.body.iter().map(BlockItem::Statement).collect();
        let header = TextRange::new(lambda.range.start(), lambda.header_end);
        let outer_ends_lambda = std::mem::replace(&mut self.ends_lambda, true);
        let outer_in_pattern = std::mem::replace(&mut self.in_pattern, false);
        self.in_block(|formatter| formatter.block(&items, BlockScope::Function, Some(header)));
        self.ends_lambda = outer_ends_lambda;
        self.in_pattern = outer_in_pattern;
        self.end_lambda();
    }

    fn lambda_header(&mut self, lambda: &ExprLambda) {
        self.token(lambda.range.start(), "func");
        if let Some(name) = lambda.name {
            self.write(" ");
            self.source_token(name.range);
        }
        let suffix_width = self.return_type_width(lambda.returns) + 1;
        self.parameters(&lambda.parameters, Suffix::of_width(suffix_width));
        self.return_type(lambda.returns);
        self.token(lambda.header_end - TextSize::new(1), ":");
    }

    /// Only a single statement without a body can be on the same line as the
    /// header.
    fn flat_lambda(&mut self, lambda: &ExprLambda) {
        match lambda.body.body.as_slice() {
            [
                statement @ (Stmt::Pass(_)
                | Stmt::Break(_)
                | Stmt::Continue(_)
                | Stmt::Breakpoint(_)
                | Stmt::Expr(_)
                | Stmt::Return(_)
                | Stmt::Var(_)
                | Stmt::Const(_)),
            ] => {
                self.lambda_header(lambda);
                self.write(" ");
                self.simple_statement(statement);
            }
            _ => self.fail(),
        }
    }
}

/// Whether an expression can be split without brackets of its own, so that it
/// goes on separate lines inside parentheses.
fn splits_in_parentheses(expression: &Expr) -> bool {
    match expression {
        Expr::Binary(_) | Expr::TypeTest(_) | Expr::Cast(_) | Expr::Ternary(_) => true,
        Expr::Attribute(_) | Expr::Call(_) | Expr::Subscript(_) => {
            is_attribute_chain(expression) && !contains_lambda(expression)
        }
        _ => false,
    }
}
