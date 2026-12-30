use nagg_ast::{StmtFunction, TextRange};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn function_arguments_number(checker: &mut Checker, function: &StmtFunction) {
    let maximum = checker.settings.max_function_arguments;
    if checker.is_enabled(Rule::FunctionArgumentsNumber)
        && function.parameters.parameters.len() > maximum
    {
        let noun = if maximum == 1 {
            "argument"
        } else {
            "arguments"
        };
        checker.report(
            Rule::FunctionArgumentsNumber,
            format!(
                "Function \"{}\" has more than {maximum} {noun}",
                function.name.text(checker.source)
            ),
            TextRange::new(function.range.start(), function.name.range.end()),
        );
    }
}
