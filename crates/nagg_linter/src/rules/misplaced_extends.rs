use nagg_ast::{Module, Ranged, Stmt, StmtClass};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn script_extends(checker: &mut Checker, module: &Module) {
    if !checker.is_enabled(Rule::MisplacedExtends) {
        return;
    }
    let mut has_members = false;
    let mut has_class_name = false;
    let mut has_extends = false;
    for statement in &module.body {
        let (keyword, is_repeated) = match statement {
            Stmt::Annotation(_) | Stmt::Expr(_) => continue,
            Stmt::ClassName(node) => {
                if node.superclass.is_some() && has_extends {
                    report(checker, "extends", "can only be used once", statement);
                    continue;
                }
                let is_repeated = has_class_name;
                has_class_name = true;
                has_extends |= node.superclass.is_some();
                ("class_name", is_repeated)
            }
            Stmt::Extends(_) => {
                let is_repeated = has_extends;
                has_extends = true;
                ("extends", is_repeated)
            }
            _ => {
                has_members = true;
                continue;
            }
        };
        let problem = if is_repeated {
            "can only be used once"
        } else if has_members {
            "has to come before the members of the class"
        } else {
            continue;
        };
        report(checker, keyword, problem, statement);
    }
}

/// The body of an inner class can only start with `extends`, unless its header
/// has it.
pub(crate) fn inner_class_extends(checker: &mut Checker, class: &StmtClass) {
    if !checker.is_enabled(Rule::MisplacedExtends) {
        return;
    }
    let mut has_extends = class.superclass.is_some();
    for (index, statement) in class.body.body.iter().enumerate() {
        match statement {
            Stmt::ClassName(_) => {
                report(
                    checker,
                    "class_name",
                    "can't be in an inner class",
                    statement,
                );
            }
            Stmt::Extends(_) => {
                if has_extends {
                    report(checker, "extends", "can only be used once", statement);
                } else if index > 0 {
                    let problem = "has to come before the members of the class";
                    report(checker, "extends", problem, statement);
                }
                has_extends = true;
            }
            _ => {}
        }
    }
}

fn report(checker: &mut Checker, keyword: &str, problem: &str, statement: &Stmt) {
    checker.report(
        Rule::MisplacedExtends,
        format!("`{keyword}` {problem}"),
        statement.range(),
    );
}
