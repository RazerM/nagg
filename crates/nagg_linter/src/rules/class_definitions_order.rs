use nagg_ast::{Identifier, Ranged, Stmt, StmtVar, TextRange, TextSize};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn class_definitions_order(
    checker: &mut Checker,
    class: Option<Identifier>,
    body: &[Stmt],
) {
    if !checker.is_enabled(Rule::ClassDefinitionsOrder) {
        return;
    }
    let settings = checker.settings;
    let order = &settings.class_definitions_order;
    let rank = |section: &str| order.iter().position(|other| other == section);

    let mut current_section = order.first().map_or("", String::as_str);
    let mut annotations = Vec::new();
    for statement in body {
        if let Stmt::Annotation(annotation) = statement {
            let name = annotation.name.text(checker.source);
            // Groups are for the exported variables after them, but don't export
            // a variable.
            if matches!(name, "export_category" | "export_group" | "export_subgroup") {
                continue;
            }
            if name != "tool" {
                annotations.push(name);
                continue;
            }
        }
        let annotations = std::mem::take(&mut annotations);
        let Some(section) = section(statement, &annotations, checker.source) else {
            continue;
        };
        match (rank(section), rank(current_section)) {
            (Some(section_rank), Some(current_rank)) => {
                if section_rank >= current_rank {
                    current_section = section;
                } else {
                    let message = match class {
                        Some(name) => format!(
                            "Definition out of order in class `{}`",
                            name.text(checker.source)
                        ),
                        None => "Definition out of order".to_string(),
                    };
                    checker.report(
                        Rule::ClassDefinitionsOrder,
                        message,
                        declaration_range(statement),
                    );
                }
            }
            _ => checker.report(
                Rule::ClassDefinitionsOrder,
                format!("Option `class-definitions-order` doesn't include `{section}`"),
                declaration_range(statement),
            ),
        }
    }
}

/// A member up to its name, without its value or body.
fn declaration_range(statement: &Stmt) -> TextRange {
    let range = statement.range();
    let name = match statement {
        Stmt::Signal(node) => node.name,
        Stmt::Const(node) => node.name,
        Stmt::Var(node) => node.name,
        Stmt::Function(node) => node.name,
        Stmt::Enum(node) => match node.name {
            Some(name) => name,
            None => return TextRange::at(range.start(), TextSize::of("enum")),
        },
        _ => return range,
    };
    TextRange::new(range.start(), name.range.end())
}

/// The section a member belongs to. `pass` and inner classes can be anywhere.
fn section(statement: &Stmt, annotations: &[&str], source: &str) -> Option<&'static str> {
    Some(match statement {
        Stmt::Annotation(_) => "tools",
        Stmt::ClassName(node) if node.superclass.is_none() => "classnames",
        Stmt::ClassName(_) | Stmt::Extends(_) => "extends",
        Stmt::Expr(_) => "docstrings",
        Stmt::Signal(_) => "signals",
        Stmt::Enum(_) => "enums",
        Stmt::Const(_) => "consts",
        Stmt::Var(node) => variable_section(node, annotations, source),
        Stmt::Function(_) => "others",
        _ => return None,
    })
}

fn variable_section(variable: &StmtVar, annotations: &[&str], source: &str) -> &'static str {
    if variable.is_static {
        return "staticvars";
    }
    if annotations.iter().any(|name| name.starts_with("export")) {
        return "exports";
    }
    let is_private = variable.name.text(source).starts_with('_');
    match (annotations.contains(&"onready"), is_private) {
        (false, false) => "pubvars",
        (false, true) => "prvvars",
        (true, false) => "onreadypubvars",
        (true, true) => "onreadyprvvars",
    }
}
