use nagg_ast::{Expr, ExprBinary, OperatorKind, Ranged, TextRange, TokenKind};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

pub(crate) fn unnecessary_keys(checker: &mut Checker, binary: &ExprBinary) {
    if !checker.is_enabled(Rule::UnnecessaryKeys) {
        return;
    }
    for (operator, operand) in &binary.rest {
        if !matches!(
            operator.kind,
            OperatorKind::Token(TokenKind::In) | OperatorKind::NotIn
        ) {
            continue;
        }
        let Expr::Call(call) = operand.without_parentheses() else {
            continue;
        };
        let Expr::Attribute(callee) = &call.callee else {
            continue;
        };
        if callee.attribute.text(checker.source) != "keys" || !call.arguments.arguments.is_empty() {
            continue;
        }
        let keys = TextRange::new(callee.value.end(), call.range.end());
        // The receiver could be a custom class with its own `keys()` method.
        let fix = (!checker.source[keys].contains('#'))
            .then(|| Fix::unsafe_to_apply(vec![Edit::delete(keys)]));
        checker.report_with_fix(
            Rule::UnnecessaryKeys,
            "Dictionary membership tests don't need `keys()`",
            TextRange::new(callee.attribute.range.start(), call.range.end()),
            fix,
        );
    }
}
