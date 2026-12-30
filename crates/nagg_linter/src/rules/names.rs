//! Rules that check names against a pattern from the settings.
//!
//! Each rule covers one kind of declaration. Variables and constants that hold
//! a loaded resource have rules of their own, because a script or scene is
//! usually named like a class.

use nagg_ast::{Expr, Identifier, Parameters, Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn statement_names(checker: &mut Checker, statement: &Stmt, is_in_function: bool) {
    match statement {
        Stmt::ClassName(node) if node.superclass.is_none() => {
            check_name(checker, Rule::ClassName, node.name);
        }
        Stmt::Class(node) => check_name(checker, Rule::SubClassName, node.name),
        // Only functions with a body are checked, like in gdtoolkit. An
        // abstract function's name is checked where it is implemented.
        Stmt::Function(node) if node.body.is_some() => {
            check_name(checker, Rule::FunctionName, node.name);
        }
        Stmt::Signal(node) => check_name(checker, Rule::SignalName, node.name),
        Stmt::Enum(node) => {
            if let Some(name) = node.name {
                check_name(checker, Rule::EnumName, name);
            }
            for element in &node.elements {
                check_name(checker, Rule::EnumElementName, element.name);
            }
        }
        Stmt::For(node) => check_name(checker, Rule::LoopVariableName, node.variable),
        Stmt::Const(node) => {
            let rule = match loader(Some(&node.value), checker.source) {
                Some(_) => Rule::LoadConstantName,
                None => Rule::ConstantName,
            };
            check_name(checker, rule, node.name);
        }
        Stmt::Var(node) => {
            let rule = match (is_in_function, loader(node.value.as_ref(), checker.source)) {
                (false, None) => Rule::ClassVariableName,
                (false, Some(_)) => Rule::ClassLoadVariableName,
                (true, None) => Rule::FunctionVariableName,
                (true, Some(Loader::Preload)) => Rule::FunctionPreloadVariableName,
                // gdtoolkit has no rule for these.
                (true, Some(Loader::Load)) => return,
            };
            check_name(checker, rule, node.name);
        }
        _ => {}
    }
}

pub(crate) fn parameter_names(checker: &mut Checker, parameters: &Parameters) {
    for parameter in &parameters.parameters {
        check_name(checker, Rule::FunctionArgumentName, parameter.name);
    }
}

#[derive(Clone, Copy)]
enum Loader {
    Load,
    Preload,
}

/// How `value` loads a resource, if that is all it does.
fn loader(value: Option<&Expr>, source: &str) -> Option<Loader> {
    let Some(Expr::Call(call)) = value.map(Expr::without_parentheses) else {
        return None;
    };
    let Expr::Name(callee) = &call.callee else {
        return None;
    };
    match callee.text(source) {
        "load" => Some(Loader::Load),
        "preload" => Some(Loader::Preload),
        _ => None,
    }
}

fn check_name(checker: &mut Checker, rule: Rule, identifier: Identifier) {
    if !checker.is_enabled(rule) {
        return;
    }
    let name = identifier.text(checker.source);
    if checker.settings.name_patterns.is_match(rule, name) {
        return;
    }
    let description = match rule {
        Rule::FunctionName => "Function",
        Rule::ClassName | Rule::SubClassName => "Class",
        Rule::SignalName => "Signal",
        Rule::EnumName => "Enum",
        Rule::EnumElementName => "Enum element",
        Rule::LoopVariableName => "Loop variable",
        Rule::FunctionArgumentName => "Function argument",
        Rule::FunctionVariableName => "Function-scope variable",
        Rule::FunctionPreloadVariableName => "Function-scope preload variable",
        Rule::ConstantName => "Constant",
        Rule::LoadConstantName => "Constant (load/preload)",
        Rule::ClassVariableName => "Class-scope variable",
        _ => "Class-scope load/preload variable",
    };
    checker.report(
        rule,
        format!("{description} name `{name}` is not valid"),
        identifier.range(),
    );
}
