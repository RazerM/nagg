use nagg_ast::comparable::expressions_are_equivalent;
use nagg_ast::{Expr, MatchItem, Ranged, Stmt, StmtFor, StmtWhile, Suite};

use crate::Rule;
use crate::checker::Checker;
use crate::rules::returns::{has_else, matches_everything};

/// Methods that can move or remove elements the loop hasn't visited yet.
const MUTATING_FUNCTIONS: [&str; 14] = [
    "assign",
    "clear",
    "erase",
    "insert",
    "pop_at",
    "pop_back",
    "pop_front",
    "push_front",
    "remove_at",
    "resize",
    "reverse",
    "shuffle",
    "sort",
    "sort_custom",
];

pub(crate) fn loop_mutation(checker: &mut Checker, node: &StmtFor) {
    let collection = node.iterable.without_parentheses();
    if checker.is_enabled(Rule::LoopMutation) && is_variable(collection) {
        // Strings are iterable, but methods such as reverse() return a copy.
        if let Expr::Name(name) = collection
            && checker.is_string_variable(name.text(checker.source))
        {
            return;
        }
        let can_repeat = CanRepeat {
            after_end: true,
            after_break: false,
            after_continue: true,
        };
        check_suite(checker, collection, &node.body, can_repeat);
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

/// Whether the loop can start another iteration after each way out of a block.
#[derive(Clone, Copy)]
struct CanRepeat {
    after_end: bool,
    after_break: bool,
    after_continue: bool,
}

/// Reports mutations that another iteration can follow. Goes through the
/// statements in reverse to know what can happen after each of them, and
/// returns whether another iteration can start after `suite` runs.
fn check_suite(
    checker: &mut Checker,
    collection: &Expr,
    suite: &Suite,
    mut can_repeat: CanRepeat,
) -> bool {
    for statement in suite.body.iter().rev() {
        can_repeat.after_end = match statement {
            Stmt::Return(_) => false,
            Stmt::Break(_) => can_repeat.after_break,
            Stmt::Continue(_) => can_repeat.after_continue,
            Stmt::If(node) => {
                let mut repeats = !has_else(node) && can_repeat.after_end;
                for branch in &node.branches {
                    repeats |= check_suite(checker, collection, &branch.body, can_repeat);
                }
                repeats
            }
            Stmt::Match(node) => {
                let mut repeats = !matches_everything(node) && can_repeat.after_end;
                for item in &node.body {
                    if let MatchItem::Branch(branch) = item {
                        repeats |= check_suite(checker, collection, &branch.body, can_repeat);
                    }
                }
                repeats
            }
            Stmt::While(node)
                if &checker.source[node.test.without_parentheses().range()] == "true"
                    && !has_break(&node.body) =>
            {
                false
            }
            Stmt::For(StmtFor { body, .. }) | Stmt::While(StmtWhile { body, .. }) => {
                let after_inner_loop = can_repeat.after_end;
                let can_repeat = CanRepeat {
                    after_end: after_inner_loop,
                    after_break: after_inner_loop,
                    after_continue: after_inner_loop,
                };
                check_suite(checker, collection, body, can_repeat);
                after_inner_loop
            }
            Stmt::Expr(node) => {
                if can_repeat.after_end {
                    check_expression(checker, collection, &node.value);
                }
                can_repeat.after_end
            }
            _ => can_repeat.after_end,
        };
    }
    can_repeat.after_end
}

/// Only a break in this loop can take control past `while true`.
fn has_break(body: &Suite) -> bool {
    body.body.iter().any(|statement| match statement {
        Stmt::Break(_) => true,
        Stmt::If(node) => node.branches.iter().any(|branch| has_break(&branch.body)),
        Stmt::Match(node) => node
            .body
            .iter()
            .any(|item| matches!(item, MatchItem::Branch(branch) if has_break(&branch.body))),
        _ => false,
    })
}

fn check_expression(checker: &mut Checker, collection: &Expr, expression: &Expr) {
    if let Expr::Call(call) = expression
        && let Expr::Attribute(callee) = &call.callee
        && let name = callee.attribute.text(checker.source)
        && MUTATING_FUNCTIONS.contains(&name)
        && expressions_are_equivalent(&callee.value, collection, checker.source)
        && checker.reported_mutations.insert(call.range)
    {
        let collection = &checker.source[collection.range()];
        checker.report(
            Rule::LoopMutation,
            format!("Avoid `{name}()` while iterating over `{collection}`"),
            call.range,
        );
    }
}
