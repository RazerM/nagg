use nagg_ast::{MatchItem, Ranged, Stmt, StmtFunction, StmtReturn, TextRange, TextSize};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn max_returns(checker: &mut Checker, function: &StmtFunction) {
    let Some(body) = &function.body else {
        return;
    };
    if !checker.is_enabled(Rule::MaxReturns) {
        return;
    }
    let maximum = checker.settings.max_returns;
    let mut returns = Vec::new();
    collect_returns(&body.body, &mut returns);
    if returns.len() > maximum
        && let Some(last) = returns.last()
    {
        let noun = if maximum == 1 {
            "statement"
        } else {
            "statements"
        };
        checker.report(
            Rule::MaxReturns,
            format!(
                "Function \"{}\" has more than {maximum} return {noun}",
                function.name.text(checker.source)
            ),
            TextRange::at(last.start(), TextSize::of("return")),
        );
    }
}

fn collect_returns<'a>(body: &'a [Stmt], returns: &mut Vec<&'a StmtReturn>) {
    for statement in body {
        match statement {
            Stmt::Return(node) => returns.push(node),
            Stmt::If(node) => {
                for branch in &node.branches {
                    collect_returns(&branch.body.body, returns);
                }
            }
            Stmt::While(node) => collect_returns(&node.body.body, returns),
            Stmt::For(node) => collect_returns(&node.body.body, returns),
            Stmt::Match(node) => {
                for item in &node.body {
                    if let MatchItem::Branch(branch) = item {
                        collect_returns(&branch.body.body, returns);
                    }
                }
            }
            _ => {}
        }
    }
}
