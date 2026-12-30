use nagg_ast::{Ranged, StmtIf};

use crate::Rule;
use crate::checker::Checker;
use crate::rules::returns::always_returns;

pub(crate) fn no_elif_return(checker: &mut Checker, statement: &StmtIf) {
    if !checker.is_enabled(Rule::NoElifReturn) {
        return;
    }
    for branches in statement.branches.windows(2) {
        let [previous, branch] = branches else {
            break;
        };
        if branch.test.is_none() || !always_returns(&previous.body) {
            break;
        }
        checker.report(
            Rule::NoElifReturn,
            "Unnecessary \"elif\" after \"return\"",
            branch.range(),
        );
    }
}
