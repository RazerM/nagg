use nagg_ast::comparable::expressions_are_equivalent;
use nagg_ast::visitor::{Visitor, walk_expression};
use nagg_ast::{
    Expr, MatchItem, OperatorKind, Ranged, Stmt, StmtFor, StmtWhile, Suite, TextRange, TokenKind,
};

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
        let mut mutations = Mutations {
            source: checker.source,
            collection,
            calls: Vec::new(),
        };
        check_suite(&mut mutations, &node.body, can_repeat);
        for (name, range) in mutations.calls {
            if checker.reported_mutations.insert(range) {
                let collection = &checker.source[collection.range()];
                checker.report(
                    Rule::LoopMutation,
                    format!("Avoid `{name}()` while iterating over `{collection}`"),
                    range,
                );
            }
        }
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

/// Walks `suite` in reverse to collect mutations that can be followed by
/// another iteration. Returns whether entering `suite` can lead to another
/// iteration.
fn check_suite(mutations: &mut Mutations, suite: &Suite, mut can_repeat: CanRepeat) -> bool {
    let start = mutations.calls.len();
    for statement in suite.body.iter().rev() {
        can_repeat.after_end = match statement {
            Stmt::Return(_) => false,
            Stmt::Break(_) => can_repeat.after_break,
            Stmt::Continue(_) => can_repeat.after_continue,
            Stmt::If(node) => {
                let mut repeats = !has_else(node) && can_repeat.after_end;
                for branch in node.branches.iter().rev() {
                    repeats |= check_suite(mutations, &branch.body, can_repeat);
                    if repeats && let Some(test) = &branch.test {
                        mutations.visit_expression(test);
                    }
                }
                repeats
            }
            Stmt::Match(node) => {
                let mut repeats = !matches_everything(node) && can_repeat.after_end;
                for item in node.body.iter().rev() {
                    if let MatchItem::Branch(branch) = item {
                        repeats |= check_suite(mutations, &branch.body, can_repeat);
                        if repeats && let Some(guard) = &branch.guard {
                            mutations.visit_expression(guard);
                        }
                    }
                }
                if repeats {
                    mutations.visit_expression(&node.subject);
                }
                repeats
            }
            Stmt::While(node)
                if &mutations.source[node.test.without_parentheses().range()] == "true"
                    && !has_break(&node.body) =>
            {
                false
            }
            Stmt::For(StmtFor {
                body,
                iterable: test,
                ..
            })
            | Stmt::While(StmtWhile { body, test, .. }) => {
                if can_repeat.after_end {
                    mutations.visit_expression(test);
                    check_suite(
                        mutations,
                        body,
                        CanRepeat {
                            after_end: true,
                            after_break: true,
                            after_continue: true,
                        },
                    );
                }
                can_repeat.after_end
            }
            _ => {
                // Later calls in this block operate on the replacement. The
                // right-hand side can still mutate the original collection.
                if mutations.calls.len() > start && mutations.reassigns_collection(statement) {
                    mutations.calls.truncate(start);
                }
                if can_repeat.after_end {
                    mutations.visit_statement(statement);
                }
                can_repeat.after_end
            }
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

struct Mutations<'a> {
    source: &'a str,
    collection: &'a Expr,
    calls: Vec<(&'a str, TextRange)>,
}

impl Mutations<'_> {
    fn reassigns_collection(&self, statement: &Stmt) -> bool {
        let Stmt::Expr(node) = statement else {
            return false;
        };
        let Expr::Assignment(assignment) = &node.value else {
            return false;
        };
        assignment.operator.kind == OperatorKind::Token(TokenKind::Equal)
            && expressions_are_equivalent(&assignment.target, self.collection, self.source)
            && !expressions_are_equivalent(&assignment.value, self.collection, self.source)
    }
}

impl<'ast> Visitor<'ast> for Mutations<'_> {
    fn visit_expression(&mut self, expression: &'ast Expr) {
        if matches!(expression, Expr::Lambda(_)) {
            return;
        }
        if let Expr::Call(call) = expression
            && let Expr::Attribute(callee) = &call.callee
            && let name = callee.attribute.text(self.source)
            && MUTATING_FUNCTIONS.contains(&name)
            && expressions_are_equivalent(&callee.value, self.collection, self.source)
        {
            self.calls.push((name, call.range));
        }
        walk_expression(self, expression);
    }
}
