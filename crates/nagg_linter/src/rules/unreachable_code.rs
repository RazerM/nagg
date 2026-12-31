use nagg_ast::{Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;
use crate::rules::returns::ends_block;

pub(crate) fn unreachable_code(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::UnreachableCode) {
        return;
    }
    let Some(end) = body.iter().position(ends_block) else {
        return;
    };
    let next = body[end + 1..]
        .iter()
        .find(|statement| !matches!(statement, Stmt::Annotation(_) | Stmt::Pass(_)));
    if let Some(next) = next {
        checker.report(Rule::UnreachableCode, "Code never runs", next.range());
    }
}
