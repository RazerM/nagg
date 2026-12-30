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
    // The others are compared with the result of the first comparison.
    let Some((_, right)) = binary.rest.first() else {
        return;
    };
    if expressions_are_equivalent(&binary.first, right, checker.source) {
        checker.report(
            Rule::ComparisonWithItself,
            "Redundant comparison",
            binary.first.range().cover(right.range()),
        );
    }
}
