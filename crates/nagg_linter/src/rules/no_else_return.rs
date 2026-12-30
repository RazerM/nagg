use nagg_ast::{Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;
use crate::rules::returns::always_returns;

pub(crate) fn no_else_return(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::NoElseReturn) {
        return;
    }
    for statement in body {
        let Stmt::If(statement) = statement else {
            continue;
        };
        let Some((last, others)) = statement.branches.split_last() else {
            continue;
        };
        if last.test.is_some() || !others.iter().all(|branch| always_returns(&branch.body)) {
            continue;
        }
        let source = checker.source;
        let has_conflict = variable_names(&last.body.body, source)
            .any(|name| variable_names(body, source).any(|other| other == name));
        if !has_conflict {
            checker.report(
                Rule::NoElseReturn,
                "Unnecessary \"else\" after \"return\"",
                last.range(),
            );
        }
    }
}

fn variable_names<'a>(body: &'a [Stmt], source: &'a str) -> impl Iterator<Item = &'a str> {
    body.iter().filter_map(move |statement| match statement {
        Stmt::Var(variable) => Some(variable.name.text(source)),
        _ => None,
    })
}
