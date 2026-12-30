use nagg_ast::{Ranged, StmtFunction};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn unused_argument(checker: &mut Checker, function: &StmtFunction) {
    if function.body.is_none() || !checker.is_enabled(Rule::UnusedArgument) {
        return;
    }
    for parameter in &function.parameters.parameters {
        let name = parameter.name.text(checker.source);
        if !name.starts_with('_') && checker.names.count(function.range(), name) == 1 {
            checker.report(
                Rule::UnusedArgument,
                format!("Unused function argument \"{name}\""),
                parameter.name.range(),
            );
        }
    }
}
