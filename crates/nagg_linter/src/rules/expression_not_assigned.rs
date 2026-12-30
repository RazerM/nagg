use nagg_ast::{Expr, Ranged, StringKind};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn expression_not_assigned(checker: &mut Checker, expression: &Expr) {
    if !checker.is_enabled(Rule::ExpressionNotAssigned) {
        return;
    }
    let expression = expression.without_parentheses();
    let has_effect = match expression {
        Expr::Assignment(_) | Expr::Await(_) | Expr::Call(_) | Expr::Lambda(_) => true,
        // Standalone strings are used as docstrings.
        Expr::String(string) => string.kind == StringKind::Regular,
        _ => false,
    };
    if !has_effect {
        checker.report(
            Rule::ExpressionNotAssigned,
            "Expression has no effect",
            expression.range(),
        );
    }
}
