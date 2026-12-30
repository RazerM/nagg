use nagg_ast::{Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn not_in_loop(checker: &mut Checker, statement: &Stmt) {
    if !checker.is_enabled(Rule::NotInLoop) {
        return;
    }
    let keyword = &checker.source[statement.range()];
    checker.report(
        Rule::NotInLoop,
        format!("\"{keyword}\" outside of a loop"),
        statement.range(),
    );
}
