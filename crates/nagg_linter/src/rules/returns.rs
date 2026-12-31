use nagg_ast::{Expr, MatchItem, Stmt, StmtIf, StmtMatch, Suite};

/// Whether running `suite` always reaches a `return`. Loops aren't considered,
/// because their body may not run.
pub(crate) fn always_returns(suite: &Suite) -> bool {
    always_ends(suite, |statement| matches!(statement, Stmt::Return(_)))
}

/// Returns true if every path through `statement` exits the current block.
pub(crate) fn ends_block(statement: &Stmt) -> bool {
    statement_ends(statement, |statement| {
        matches!(
            statement,
            Stmt::Return(_) | Stmt::Break(_) | Stmt::Continue(_)
        )
    })
}

fn always_ends(suite: &Suite, is_end: fn(&Stmt) -> bool) -> bool {
    suite
        .body
        .iter()
        .any(|statement| statement_ends(statement, is_end))
}

fn statement_ends(statement: &Stmt, is_end: fn(&Stmt) -> bool) -> bool {
    match statement {
        Stmt::If(node) => if_ends(node, is_end),
        Stmt::Match(node) => match_ends(node, is_end),
        _ => is_end(statement),
    }
}

fn if_ends(statement: &StmtIf, is_end: fn(&Stmt) -> bool) -> bool {
    has_else(statement)
        && statement
            .branches
            .iter()
            .all(|branch| always_ends(&branch.body, is_end))
}

fn match_ends(statement: &StmtMatch, is_end: fn(&Stmt) -> bool) -> bool {
    matches_everything(statement)
        && statement.body.iter().all(|item| match item {
            MatchItem::Branch(branch) => always_ends(&branch.body, is_end),
            _ => true,
        })
}

pub(crate) fn has_else(statement: &StmtIf) -> bool {
    statement
        .branches
        .last()
        .is_some_and(|branch| branch.test.is_none())
}

/// Whether the `match` always takes a branch.
pub(crate) fn matches_everything(statement: &StmtMatch) -> bool {
    statement.body.iter().any(|item| {
        // A pattern with a guard doesn't match everything.
        matches!(item, MatchItem::Branch(branch) if branch.guard.is_none()
        && branch.patterns.iter().any(|pattern| {
            matches!(pattern, Expr::PatternWildcard(_) | Expr::PatternBinding(_))
        }))
    })
}
