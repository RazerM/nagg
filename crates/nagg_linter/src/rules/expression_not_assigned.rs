use nagg_ast::{Expr, Precedence, Ranged, StringKind};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn expression_not_assigned(checker: &mut Checker, expression: &Expr) {
    if !checker.is_enabled(Rule::ExpressionNotAssigned) {
        return;
    }
    let expression = expression.without_parentheses();
    // Standalone strings are used as docstrings.
    let is_docstring =
        matches!(expression, Expr::String(string) if string.kind == StringKind::Regular);
    if !is_docstring && !has_effect(expression) {
        checker.report(
            Rule::ExpressionNotAssigned,
            "Expression has no effect",
            expression.range(),
        );
    }
}

fn has_effect(expression: &Expr) -> bool {
    match expression.without_parentheses() {
        Expr::Assignment(_) | Expr::Await(_) | Expr::Call(_) => true,
        // `is_ready and start()` is a short form of an `if` statement.
        Expr::Binary(binary) => {
            matches!(
                binary.precedence,
                Precedence::LogicAnd | Precedence::LogicOr
            ) && std::iter::once(&binary.first)
                .chain(binary.rest.iter().map(|(_, operand)| operand))
                .any(has_effect)
        }
        Expr::Ternary(ternary) => [&ternary.body, &ternary.test, &ternary.orelse]
            .into_iter()
            .any(has_effect),
        _ => false,
    }
}
