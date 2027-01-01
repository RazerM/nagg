use nagg_ast::visitor::{Visitor, walk_expression};
use nagg_ast::{Expr, ExprBinary, ExprCall, OperatorKind, Ranged, TextRange, TokenKind};

use crate::Rule;
use crate::checker::Checker;

const FUNCTIONS_WITH_EFFECT: [&str; 9] = [
    "append",
    "erase",
    "get_or_add",
    "pop_at",
    "pop_back",
    "pop_front",
    "push_back",
    "resize",
    "set",
];

pub(crate) fn assert_with_effect(checker: &mut Checker, call: &ExprCall) {
    if let Expr::Name(callee) = &call.callee
        && callee.text(checker.source) == "assert"
        && let Some(condition) = call.arguments.arguments.first()
        && checker.is_enabled(Rule::AssertWithEffect)
    {
        let mut effects = Effects {
            source: checker.source,
            first: None,
        };
        effects.visit_expression(condition);
        if let Some(range) = effects.first {
            checker.report(
                Rule::AssertWithEffect,
                "Move this expression outside `assert` so it runs in release builds",
                range,
            );
        }
    }
}

struct Effects<'a> {
    source: &'a str,
    first: Option<TextRange>,
}

impl Effects<'_> {
    fn has_effect(&self, expression: &Expr) -> bool {
        match expression {
            Expr::Await(_) => true,
            Expr::Call(call) => function_name(call, self.source).is_some_and(|name| {
                FUNCTIONS_WITH_EFFECT.contains(&name) || name.starts_with("store_")
            }),
            _ => false,
        }
    }

    /// A comparison like `config.load(path) == OK` suggests a side effect.
    /// Getters usually just report the result of an earlier operation.
    fn compared_with_ok<'a>(&self, binary: &'a ExprBinary) -> Option<&'a ExprCall> {
        let [(operator, right)] = binary.rest.as_slice() else {
            return None;
        };
        if !matches!(
            operator.kind,
            OperatorKind::Token(TokenKind::EqualEqual | TokenKind::BangEqual)
        ) {
            return None;
        }
        let operands = [&binary.first, right].map(Expr::without_parentheses);
        let has_ok = operands
            .iter()
            .any(|operand| matches!(operand, Expr::Name(name) if name.text(self.source) == "OK"));
        operands.into_iter().find_map(|operand| match operand {
            Expr::Call(call) if has_ok => {
                let is_getter = function_name(call, self.source)
                    .is_none_or(|name| name.starts_with("get_") || name.ends_with("_error"));
                (!is_getter).then_some(&**call)
            }
            _ => None,
        })
    }
}

impl<'a> Visitor<'a> for Effects<'_> {
    fn visit_expression(&mut self, expression: &'a Expr) {
        if self.first.is_some() || matches!(expression, Expr::Lambda(_)) {
            return;
        }
        if self.has_effect(expression) {
            self.first = Some(expression.range());
        } else if let Expr::Binary(binary) = expression
            && let Some(call) = self.compared_with_ok(binary)
        {
            self.first = Some(call.range);
        }
        walk_expression(self, expression);
    }
}

fn function_name<'a>(call: &ExprCall, source: &'a str) -> Option<&'a str> {
    match &call.callee {
        Expr::Name(name) => Some(name.text(source)),
        Expr::Attribute(attribute) => Some(attribute.attribute.text(source)),
        _ => None,
    }
}
