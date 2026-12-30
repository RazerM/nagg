use nagg_ast::{Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn unnecessary_pass(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::UnnecessaryPass) {
        return;
    }
    let has_other_statement = body.iter().any(|statement| {
        !matches!(
            statement,
            Stmt::Pass(_) | Stmt::Annotation(_) | Stmt::Function(_) | Stmt::Class(_)
        )
    });
    if !has_other_statement {
        return;
    }
    for statement in body {
        if let Stmt::Pass(_) = statement {
            checker.report(
                Rule::UnnecessaryPass,
                "Unnecessary \"pass\" statement",
                statement.range(),
            );
        }
    }
}
