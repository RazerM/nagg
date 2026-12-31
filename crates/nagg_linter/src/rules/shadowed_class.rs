use std::collections::HashSet;
use std::sync::LazyLock;

use nagg_ast::{Identifier, Ranged, Stmt};

use crate::Rule;
use crate::checker::Checker;

/// Godot 4.8 classes and built-in types.
static NATIVE_CLASSES: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("native_classes.txt").lines().collect());

pub(crate) fn shadowed_class(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::ShadowedClass) {
        return;
    }
    for statement in body {
        match statement {
            Stmt::Var(node) => check_name(checker, node.name),
            Stmt::Const(node) => check_name(checker, node.name),
            Stmt::Signal(node) => check_name(checker, node.name),
            Stmt::ClassName(node) => check_name(checker, node.name),
            Stmt::Class(node) => check_name(checker, node.name),
            // Only unnamed enums introduce their values into the enclosing class scope.
            Stmt::Enum(node) => match node.name {
                Some(name) => check_name(checker, name),
                None => {
                    for element in &node.elements {
                        check_name(checker, element.name);
                    }
                }
            },
            _ => {}
        }
    }
}

fn check_name(checker: &mut Checker, identifier: Identifier) {
    let name = identifier.text(checker.source);
    if NATIVE_CLASSES.contains(name) {
        checker.report(
            Rule::ShadowedClass,
            format!("Godot already has a type called `{name}`"),
            identifier.range(),
        );
    }
}
