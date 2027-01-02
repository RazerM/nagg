use nagg_ast::visitor::{Visitor, walk_expression};
use nagg_ast::{
    DictionaryStyle, Expr, ExprAttribute, ExprCall, OperatorKind, Precedence, Stmt, TokenKind,
};

use crate::Rule;
use crate::checker::Checker;
use crate::rules::negated_test::is_not;

/// Checks for direct access, as in `FileAccess.open(path, FileAccess.READ).get_line()`.
pub(crate) fn unchecked_call(checker: &mut Checker, attribute: &ExprAttribute) {
    if checker.is_enabled(Rule::UncheckedOpen)
        && let Some((call, _)) = as_open_call(&attribute.value, checker.source)
    {
        report(checker, call);
    }
}

/// Checks whether the first use of an `open` result is a member access.
pub(crate) fn unchecked_variables(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::UncheckedOpen) {
        return;
    }
    let source = checker.source;
    for (index, statement) in body.iter().enumerate() {
        let (name, value) = match statement {
            Stmt::Var(node) => (node.name, node.value.as_ref()),
            Stmt::Expr(node) => match &node.value {
                Expr::Assignment(assignment)
                    if assignment.operator.kind == OperatorKind::Token(TokenKind::Equal) =>
                {
                    let Expr::Name(name) = &assignment.target else {
                        continue;
                    };
                    (*name, Some(&assignment.value))
                }
                _ => continue,
            },
            _ => continue,
        };
        let Some((call, class)) = value.and_then(|value| as_open_call(value, source)) else {
            continue;
        };
        let mut first_use = FirstUse {
            source,
            name: name.text(source),
            last_open: Some(class),
            found: None,
        };
        for statement in &body[index + 1..] {
            first_use.visit_statement(statement);
            if first_use.found.is_some() {
                break;
            }
        }
        if first_use.found == Some(Use::Attribute) {
            report(checker, call);
        }
    }
}

fn report(checker: &mut Checker, call: &ExprCall) {
    checker.report(
        Rule::UncheckedOpen,
        "Check for `null` before using the result of this call",
        call.range,
    );
}

fn as_open_call<'a, 'src>(
    expression: &'a Expr,
    source: &'src str,
) -> Option<(&'a ExprCall, &'src str)> {
    let Expr::Call(call) = expression.without_parentheses() else {
        return None;
    };
    let (class, method) = access_method(call, source)?;
    method.starts_with("open").then_some((call, class))
}

fn access_method<'src>(call: &ExprCall, source: &'src str) -> Option<(&'src str, &'src str)> {
    let Expr::Attribute(callee) = &call.callee else {
        return None;
    };
    let Expr::Name(class) = callee.value.without_parentheses() else {
        return None;
    };
    let class = class.text(source);
    matches!(class, "FileAccess" | "DirAccess").then(|| (class, callee.attribute.text(source)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Attribute,
    Other,
}

struct FirstUse<'a> {
    source: &'a str,
    name: &'a str,
    /// `FileAccess` and `DirAccess` each record the result of their most recent open.
    last_open: Option<&'a str>,
    found: Option<Use>,
}

impl FirstUse<'_> {
    fn is_variable(&self, expression: &Expr) -> bool {
        matches!(expression.without_parentheses(), Expr::Name(name) if name.text(self.source) == self.name)
    }

    fn is_open_error(&self, call: &ExprCall) -> bool {
        matches!(access_method(call, self.source), Some((class, "get_open_error")) if Some(class) == self.last_open)
    }

    /// Which way a condition goes if the open returned null.
    fn on_failure(&self, test: &Expr) -> Option<bool> {
        match test.without_parentheses() {
            expression if self.is_variable(expression) => Some(false),
            Expr::Unary(unary) if is_not(unary) => Some(!self.on_failure(&unary.operand)?),
            Expr::Call(call) if self.is_open_error(call) => Some(true),
            Expr::Binary(binary) if binary.precedence == Precedence::LogicAnd => {
                (!self.on_failure(&binary.first)?).then_some(false)
            }
            Expr::Binary(binary) if binary.precedence == Precedence::LogicOr => {
                self.on_failure(&binary.first)?.then_some(true)
            }
            Expr::Binary(binary) => {
                let [(operator, right)] = binary.rest.as_slice() else {
                    return None;
                };
                let equal = match operator.kind {
                    OperatorKind::Token(TokenKind::EqualEqual) => true,
                    OperatorKind::Token(TokenKind::BangEqual) => false,
                    _ => return None,
                };
                let [left, right] = [&binary.first, right].map(Expr::without_parentheses);
                for (value, constant) in [(left, right), (right, left)] {
                    let Expr::Name(name) = constant else {
                        continue;
                    };
                    if name.text(self.source) == "null" && self.is_variable(value) {
                        return Some(equal);
                    }
                    if name.text(self.source) == "OK"
                        && let Expr::Call(call) = value
                        && self.is_open_error(call)
                    {
                        return Some(!equal);
                    }
                }
                None
            }
            _ => None,
        }
    }
}

impl<'ast> Visitor<'ast> for FirstUse<'_> {
    fn visit_expression(&mut self, expression: &'ast Expr) {
        if self.found.is_some() {
            return;
        }
        match expression {
            Expr::Name(name) if name.text(self.source) == self.name => {
                self.found = Some(Use::Other);
            }
            Expr::Attribute(attribute) if self.is_variable(&attribute.value) => {
                self.found = Some(Use::Attribute);
            }
            Expr::Assignment(assignment) if self.is_variable(&assignment.target) => {
                self.visit_expression(&assignment.value);
                self.found.get_or_insert(Use::Other);
                return;
            }
            // In `{file = file.get_line()}`, only the value reads the variable.
            Expr::Dictionary(node) if node.style == DictionaryStyle::Equal => {
                for value in node.entries.iter().filter_map(|entry| entry.value.as_ref()) {
                    self.visit_expression(value);
                }
                return;
            }
            Expr::Call(call) if self.is_open_error(call) => self.found = Some(Use::Other),
            Expr::Call(_) => {
                // Arguments run before the call replaces the previous open error.
                walk_expression(self, expression);
                if let Some((_, class)) = as_open_call(expression, self.source)
                    && Some(class) == self.last_open
                {
                    self.last_open = None;
                }
                return;
            }
            Expr::Ternary(ternary) => {
                match self.on_failure(&ternary.test) {
                    Some(true) => self.visit_expression(&ternary.body),
                    Some(false) => self.visit_expression(&ternary.orelse),
                    None => {
                        self.visit_expression(&ternary.test);
                        self.visit_expression(&ternary.body);
                        self.visit_expression(&ternary.orelse);
                    }
                }
                return;
            }
            _ => {}
        }
        walk_expression(self, expression);
    }
}
