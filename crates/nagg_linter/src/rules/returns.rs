use nagg_ast::{Expr, MatchItem, Stmt, StmtIf, StmtMatch, Suite};

/// Whether running `suite` always reaches a `return`. Loops aren't considered,
/// because their body may not run.
pub(crate) fn always_returns(suite: &Suite) -> bool {
    suite.body.iter().any(|statement| match statement {
        Stmt::Return(_) => true,
        Stmt::If(node) => if_always_returns(node),
        Stmt::Match(node) => match_always_returns(node),
        _ => false,
    })
}

fn if_always_returns(statement: &StmtIf) -> bool {
    let has_else = statement
        .branches
        .last()
        .is_some_and(|branch| branch.test.is_none());
    has_else
        && statement
            .branches
            .iter()
            .all(|branch| always_returns(&branch.body))
}

fn match_always_returns(statement: &StmtMatch) -> bool {
    let mut has_wildcard = false;
    for item in &statement.body {
        let MatchItem::Branch(branch) = item else {
            continue;
        };
        if !always_returns(&branch.body) {
            return false;
        }
        // A pattern with a guard doesn't match everything.
        has_wildcard |= branch.guard.is_none()
            && branch.patterns.iter().any(|pattern| {
                matches!(pattern, Expr::PatternWildcard(_) | Expr::PatternBinding(_))
            });
    }
    has_wildcard
}
