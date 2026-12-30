use nagg_ast::{Ranged, StmtIf, TextRange, TextSize};

use crate::checker::Checker;
use crate::rules::returns::{always_returns, starts_line};
use crate::{Edit, Fix, Rule};

pub(crate) fn no_elif_return(checker: &mut Checker, statement: &StmtIf) {
    if !checker.is_enabled(Rule::NoElifReturn) {
        return;
    }
    let is_fixable = starts_line(checker, statement.start());
    for branches in statement.branches.windows(2) {
        let [previous, branch] = branches else {
            break;
        };
        if branch.test.is_none() || !always_returns(&previous.body) {
            break;
        }
        let keyword = TextRange::at(branch.start(), TextSize::of("elif"));
        let fix = Fix {
            edits: vec![Edit {
                range: keyword,
                content: "if",
            }],
        };
        checker.report_with_fix(
            Rule::NoElifReturn,
            "Unnecessary `elif` after `return`",
            keyword,
            is_fixable.then_some(fix),
        );
    }
}
