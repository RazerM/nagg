use nagg_ast::visitor::{Visitor, walk_expression};
use nagg_ast::{Expr, ExprAttribute, ExprCall, OperatorKind, Stmt, TokenKind};

use crate::Rule;
use crate::checker::Checker;

/// Checks for direct access, as in `FileAccess.open(path, FileAccess.READ).get_line()`.
pub(crate) fn unchecked_call(checker: &mut Checker, attribute: &ExprAttribute) {
    if checker.is_enabled(Rule::UncheckedOpen)
        && let Some(call) = as_open_call(&attribute.value, checker.source)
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
        let Some(call) = value.and_then(|value| as_open_call(value, source)) else {
            continue;
        };
        let mut first_use = FirstUse {
            source,
            name: name.text(source),
            found: None,
        };
        for statement in &body[index + 1..] {
            first_use.visit_statement(statement);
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

fn as_open_call<'a>(expression: &'a Expr, source: &str) -> Option<&'a ExprCall> {
    let Expr::Call(call) = expression.without_parentheses() else {
        return None;
    };
    let Expr::Attribute(callee) = &call.callee else {
        return None;
    };
    let Expr::Name(class) = &callee.value else {
        return None;
    };
    let is_open = matches!(class.text(source), "FileAccess" | "DirAccess")
        && callee.attribute.text(source).starts_with("open");
    is_open.then_some(call)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Attribute,
    Other,
}

struct FirstUse<'a> {
    source: &'a str,
    name: &'a str,
    found: Option<Use>,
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
            Expr::Attribute(attribute) => {
                if let Expr::Name(name) = &attribute.value
                    && name.text(self.source) == self.name
                {
                    self.found = Some(Use::Attribute);
                } else if attribute.attribute.text(self.source) == "get_open_error" {
                    self.found = Some(Use::Other);
                }
            }
            _ => {}
        }
        walk_expression(self, expression);
    }
}
