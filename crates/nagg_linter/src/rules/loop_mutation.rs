use nagg_ast::comparable::expressions_are_equivalent;
use nagg_ast::{Expr, MatchItem, Ranged, Stmt, StmtFor, Suite};

use crate::Rule;
use crate::checker::Checker;

/// Methods that can move or remove elements the loop hasn't visited yet.
const MUTATING_FUNCTIONS: [&str; 7] = [
    "erase",
    "insert",
    "pop_at",
    "pop_back",
    "pop_front",
    "push_front",
    "remove_at",
];

pub(crate) fn loop_mutation(checker: &mut Checker, node: &StmtFor) {
    let collection = node.iterable.without_parentheses();
    if checker.is_enabled(Rule::LoopMutation) && is_variable(collection) {
        check_suite(checker, collection, &node.body, false, false);
    }
}

/// Treat repeated names, attribute accesses and subscripts as references
/// to the same collection. Calls could return a fresh copy each time.
fn is_variable(expression: &Expr) -> bool {
    match expression {
        Expr::Name(_) => true,
        Expr::Attribute(attribute) => is_variable(&attribute.value),
        Expr::Subscript(subscript) => is_variable(&subscript.value),
        _ => false,
    }
}

/// If execution leaves the loop after `suite`, no further iteration can
/// observe the mutation.
fn check_suite(
    checker: &mut Checker,
    collection: &Expr,
    suite: &Suite,
    is_in_inner_loop: bool,
    leaves_loop: bool,
) {
    for (index, statement) in suite.body.iter().enumerate() {
        let leaves_loop = suite.body[index..]
            .iter()
            .find_map(|statement| match statement {
                Stmt::Return(_) => Some(true),
                Stmt::Break(_) => Some(!is_in_inner_loop),
                Stmt::Continue(_) => Some(false),
                _ => None,
            })
            .unwrap_or(leaves_loop);
        let mut check = |suite: &Suite, is_inner_loop: bool| {
            check_suite(
                checker,
                collection,
                suite,
                is_in_inner_loop || is_inner_loop,
                leaves_loop && !is_inner_loop,
            );
        };
        match statement {
            Stmt::If(node) => {
                for branch in &node.branches {
                    check(&branch.body, false);
                }
            }
            Stmt::Match(node) => {
                for item in &node.body {
                    if let MatchItem::Branch(branch) = item {
                        check(&branch.body, false);
                    }
                }
            }
            Stmt::For(node) => check(&node.body, true),
            Stmt::While(node) => check(&node.body, true),
            Stmt::Expr(node) if !leaves_loop => check_expression(checker, collection, &node.value),
            _ => {}
        }
    }
}

fn check_expression(checker: &mut Checker, collection: &Expr, expression: &Expr) {
    if let Expr::Call(call) = expression
        && let Expr::Attribute(callee) = &call.callee
        && let name = callee.attribute.text(checker.source)
        && MUTATING_FUNCTIONS.contains(&name)
        && expressions_are_equivalent(&callee.value, collection, checker.source)
    {
        let collection = &checker.source[collection.range()];
        checker.report(
            Rule::LoopMutation,
            format!("Avoid `{name}()` while iterating over `{collection}`"),
            call.range,
        );
    }
}
