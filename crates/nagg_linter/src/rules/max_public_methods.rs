use nagg_ast::{Identifier, Stmt};
use text_size::{TextRange, TextSize};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn max_public_methods(checker: &mut Checker, class: Option<Identifier>, body: &[Stmt]) {
    if !checker.is_enabled(Rule::MaxPublicMethods) {
        return;
    }
    let maximum = checker.settings.max_public_methods;
    let public_functions = body
        .iter()
        .filter(|statement| {
            matches!(statement, Stmt::Function(function)
                if !function.name.text(checker.source).starts_with('_'))
        })
        .count();
    if public_functions > maximum {
        let noun = if maximum == 1 {
            "function"
        } else {
            "functions"
        };
        let message = match class {
            Some(name) => format!(
                "Class \"{}\" has more than {maximum} public {noun}",
                name.text(checker.source)
            ),
            None => format!("Script has more than {maximum} public {noun}"),
        };
        checker.report(
            Rule::MaxPublicMethods,
            message,
            class.map_or(TextRange::empty(TextSize::new(0)), |name| name.range),
        );
    }
}
