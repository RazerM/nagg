use nagg_ast::{Expr, ExprCall};

use crate::Rule;
use crate::checker::Checker;

const PRINT_FUNCTIONS: [&str; 7] = [
    "print",
    "print_debug",
    "print_rich",
    "print_stack",
    "printraw",
    "prints",
    "printt",
];

pub(crate) fn print_call(checker: &mut Checker, call: &ExprCall) {
    if let Expr::Name(callee) = &call.callee
        && let name = callee.text(checker.source)
        && PRINT_FUNCTIONS.contains(&name)
        && checker.is_enabled(Rule::PrintCall)
    {
        checker.report(Rule::PrintCall, format!("Call to `{name}`"), callee.range);
    }
}
