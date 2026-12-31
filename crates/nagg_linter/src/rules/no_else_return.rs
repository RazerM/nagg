use nagg_ast::{IfBranch, Ranged, Stmt, TextRange, TextSize};

use crate::checker::Checker;
use crate::rules::returns::always_returns;
use crate::{Edit, Fix, Rule};

pub(crate) fn no_else_return(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::NoElseReturn) {
        return;
    }
    for (index, statement) in body.iter().enumerate() {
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
        let has_conflict = declared_names(&last.body.body, source)
            .any(|name| declared_names(body, source).any(|other| other == name));
        if !has_conflict {
            let fix = if checker.starts_line(statement.start()) {
                remove_else(checker, last, index + 1 == body.len())
            } else {
                None
            };
            checker.report_with_fix(
                Rule::NoElseReturn,
                "Unnecessary `else` after `return`",
                TextRange::at(last.start(), TextSize::of("else")),
                fix,
            );
        }
    }
}

fn declared_names<'a>(body: &'a [Stmt], source: &'a str) -> impl Iterator<Item = &'a str> {
    body.iter().filter_map(move |statement| match statement {
        Stmt::Var(variable) => Some(variable.name.text(source)),
        Stmt::Const(constant) => Some(constant.name.text(source)),
        _ => None,
    })
}

fn remove_else(checker: &Checker, branch: &IfBranch, is_last_statement: bool) -> Option<Fix> {
    let has_declaration = branch
        .body
        .body
        .iter()
        .any(|statement| matches!(statement, Stmt::Var(_) | Stmt::Const(_)));
    if has_declaration && !is_last_statement {
        return None;
    }
    let source = checker.source;
    let line_index = checker.line_index();
    let else_line = line_index.line(branch.start());
    let else_line_range = line_index.line_range(else_line);
    let indentation = &source[TextRange::new(else_line_range.start(), branch.start())];
    // A line continuation can put the `:` on another line.
    if !indentation.trim().is_empty() || branch.header_end > else_line_range.end() {
        return None;
    }

    let first = branch.body.body.first()?.start();
    let first_line = line_index.line(first);
    if first_line == else_line {
        return Some(Fix::safe(vec![Edit::delete(TextRange::new(
            branch.start(),
            first,
        ))]));
    }
    let after_else = &source[TextRange::new(branch.header_end, else_line_range.end())];
    if !after_else.trim().is_empty() {
        return None;
    }
    let body_indentation = &source[TextRange::new(line_index.line_start(first_line), first)];
    if !body_indentation.trim().is_empty() || !body_indentation.starts_with(indentation) {
        return None;
    }

    let mut edits = vec![Edit::delete(TextRange::new(
        else_line_range.start(),
        line_index.line_start(else_line + 1),
    ))];
    let last_line = line_index.line(branch.body.end());
    for line in else_line + 1..=line_index.line_count() {
        let range = line_index.line_range(line);
        let text = &source[range];
        let is_comment = text.trim_start().starts_with('#');
        // Comments after the last statement can belong to the branch as well.
        if line > last_line && !text.trim().is_empty() && !is_comment {
            break;
        }
        if checker.is_in_string(range.start()) {
            continue;
        }
        if text.starts_with(body_indentation) {
            edits.push(Edit::delete(TextRange::new(
                range.start() + TextSize::of(indentation),
                range.start() + TextSize::of(body_indentation),
            )));
        } else if !text.trim().is_empty() && !is_comment {
            // Code in brackets can be indented less than the statement.
            return None;
        }
    }
    Some(Fix::safe(edits))
}
