use std::collections::HashMap;

use nagg_ast::{Identifier, MatchItem, Ranged, Stmt, Suite, TextRange};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn unused_variable(checker: &mut Checker, scope: TextRange, body: &Suite) {
    if !checker.is_enabled(Rule::UnusedVariable) {
        return;
    }
    let mut variables = Vec::new();
    collect_variables(&body.body, &mut variables);
    let source = checker.source;
    // The same name can be declared in several blocks.
    let mut unused: HashMap<&str, usize> = HashMap::new();
    for variable in &variables {
        *unused.entry(variable.text(source)).or_default() += 1;
    }
    checker.names.remove_used(scope, &mut unused);
    for variable in &variables {
        if unused.contains_key(variable.text(source)) {
            report(checker, *variable);
        }
    }
}

pub(crate) fn report(checker: &mut Checker, variable: Identifier) {
    let name = variable.text(checker.source);
    if !name.starts_with('_') {
        checker.report(
            Rule::UnusedVariable,
            format!("Unused variable `{name}`"),
            variable.range(),
        );
    }
}

fn collect_variables(body: &[Stmt], variables: &mut Vec<Identifier>) {
    for statement in body {
        match statement {
            Stmt::Var(node) => variables.push(node.name),
            Stmt::If(node) => {
                for branch in &node.branches {
                    collect_variables(&branch.body.body, variables);
                }
            }
            Stmt::While(node) => collect_variables(&node.body.body, variables),
            Stmt::For(node) => collect_variables(&node.body.body, variables),
            Stmt::Match(node) => {
                for item in &node.body {
                    if let MatchItem::Branch(branch) = item {
                        collect_variables(&branch.body.body, variables);
                    }
                }
            }
            _ => {}
        }
    }
}
