use nagg_ast::{Ranged, Stmt, TextRange, TextSize};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

pub(crate) fn unnecessary_pass(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::UnnecessaryPass) {
        return;
    }
    let has_other_statement = body.iter().any(|statement| {
        !matches!(
            statement,
            Stmt::Pass(_)
                | Stmt::Annotation(_)
                | Stmt::Extends(_)
                | Stmt::Function(_)
                | Stmt::Class(_)
        )
    });
    if !has_other_statement {
        return;
    }
    for (index, statement) in body.iter().enumerate() {
        if let Stmt::Pass(_) = statement {
            // Without the `pass`, an annotation would apply to the next statement.
            let is_annotated = index > 0 && matches!(body[index - 1], Stmt::Annotation(_));
            let fix = if is_annotated {
                None
            } else {
                remove_statement(checker, statement.range())
            };
            checker.report_with_fix(
                Rule::UnnecessaryPass,
                "Unnecessary `pass` statement",
                statement.range(),
                fix,
            );
        }
    }
}

/// Removes a statement with its line. A trailing comment stays,
/// so there is no fix if it would apply to the next statement.
fn remove_statement(checker: &Checker, statement: TextRange) -> Option<Fix> {
    let line = checker.line_index().line(statement.start());
    let line_range = checker.line_index().line_range(line);
    let after = &checker.source[TextRange::new(statement.end(), line_range.end())];
    let rest = after.trim_start();
    if !checker.starts_line(statement.start()) || !(rest.is_empty() || rest.starts_with('#')) {
        return None;
    }
    if rest.contains("nagg:") || rest.contains("gdlint:") {
        return None;
    }
    let range = if rest.is_empty() {
        TextRange::new(
            line_range.start(),
            checker.line_index().line_start(line + 1),
        )
    } else {
        TextRange::new(statement.start(), line_range.end() - TextSize::of(rest))
    };
    Some(Fix {
        edits: vec![Edit::delete(range)],
    })
}
