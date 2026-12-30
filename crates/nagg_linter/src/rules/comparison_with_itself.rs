use nagg_ast::comparable::expressions_are_equivalent;
use nagg_ast::{ExprBinary, Precedence, Ranged};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn comparison_with_itself(checker: &mut Checker, binary: &ExprBinary) {
    if binary.precedence != Precedence::Comparison
        || !checker.is_enabled(Rule::ComparisonWithItself)
    {
        return;
    }
    let [(_, right)] = binary.rest.as_slice() else {
        return;
    };
    if expressions_are_equivalent(&binary.first, right, checker.source) {
        checker.report(
            Rule::ComparisonWithItself,
            "Redundant comparison",
            binary.range(),
        );
    }
}
