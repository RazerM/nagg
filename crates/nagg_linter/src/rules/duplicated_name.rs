use std::collections::HashMap;

use nagg_ast::visitor::{Visitor, walk_expression, walk_statement, walk_suite};
use nagg_ast::{
    Expr, Identifier, MatchItem, Module, Parameters, Property, PropertyKind, Ranged, Stmt,
    StmtEnum, Suite, TextRange,
};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn duplicated_name(checker: &mut Checker, module: &Module) {
    if !checker.is_enabled(Rule::DuplicatedName) {
        return;
    }
    let mut names = Names {
        source: checker.source,
        locals: Vec::new(),
        duplicates: Vec::new(),
    };
    names.visit_class_body(&module.body);
    for duplicate in names.duplicates {
        let name = duplicate.identifier.text(checker.source);
        let line = checker.line_index().line(duplicate.first.range.start());
        checker.report(
            Rule::DuplicatedName,
            format!(
                "\"{name}\" is already the name of {} on line {line}",
                duplicate.first.description
            ),
            duplicate.identifier.range(),
        );
    }
}

/// A name and what it was declared as.
#[derive(Clone, Copy)]
struct Declaration {
    range: TextRange,
    description: &'static str,
}

struct Duplicate {
    identifier: Identifier,
    first: Declaration,
}

struct Names<'a> {
    source: &'a str,
    /// Names in the current block and the ones around it. The names of a block
    /// are removed at its end.
    locals: Vec<(&'a str, Declaration)>,
    duplicates: Vec<Duplicate>,
}

impl<'a> Names<'a> {
    /// Adds a local name, and reports it if `self.locals[start..]` has it.
    fn declare_local(&mut self, identifier: Identifier, description: &'static str, start: usize) {
        let name = identifier.text(self.source);
        let first = self.locals[start..]
            .iter()
            .rev()
            .find(|(other, _)| *other == name);
        if let Some((_, first)) = first {
            self.duplicates.push(Duplicate {
                identifier,
                first: *first,
            });
        }
        self.locals.push((
            name,
            Declaration {
                range: identifier.range,
                description,
            },
        ));
    }

    fn declare_member(
        &mut self,
        members: &mut HashMap<&'a str, Declaration>,
        identifier: Identifier,
        description: &'static str,
    ) {
        let declaration = Declaration {
            range: identifier.range,
            description,
        };
        let first = *members
            .entry(identifier.text(self.source))
            .or_insert(declaration);
        if first.range != identifier.range {
            self.duplicates.push(Duplicate { identifier, first });
        }
    }

    fn visit_class_body(&mut self, body: &'a [Stmt]) {
        let mut members = HashMap::new();
        for statement in body {
            let (identifier, description) = match statement {
                Stmt::Var(node) => {
                    if let Some(value) = &node.value {
                        self.visit_expression(value);
                    }
                    if let Some(property) = &node.property {
                        self.visit_property(property);
                    }
                    (node.name, "a variable")
                }
                Stmt::Const(node) => {
                    self.visit_expression(&node.value);
                    (node.name, "a constant")
                }
                Stmt::Signal(node) => {
                    if let Some(parameters) = &node.parameters {
                        self.visit_parameters(parameters);
                        self.locals.clear();
                    }
                    (node.name, "a signal")
                }
                Stmt::Function(node) => {
                    self.visit_parameters(&node.parameters);
                    if let Some(body) = &node.body {
                        self.visit_suite(body);
                    }
                    self.locals.clear();
                    (node.name, "a function")
                }
                Stmt::Class(node) => {
                    self.visit_class_body(&node.body.body);
                    (node.name, "a class")
                }
                Stmt::Enum(node) => {
                    self.visit_enum(node, &mut members);
                    continue;
                }
                _ => continue,
            };
            self.declare_member(&mut members, identifier, description);
        }
    }

    /// The elements of an enum without a name are members of the class.
    fn visit_enum(&mut self, node: &StmtEnum, members: &mut HashMap<&'a str, Declaration>) {
        if let Some(name) = node.name {
            let mut elements = HashMap::new();
            for element in &node.elements {
                self.declare_member(&mut elements, element.name, "an enum element");
            }
            self.declare_member(members, name, "an enum");
        } else {
            for element in &node.elements {
                self.declare_member(members, element.name, "an enum element");
            }
        }
    }

    fn visit_property(&mut self, property: &'a Property) {
        if let PropertyKind::Accessors(accessors) = &property.kind {
            for accessor in accessors {
                if let Some(parameter) = accessor.parameter {
                    self.declare_local(parameter, "a parameter", 0);
                }
                self.visit_suite(&accessor.body);
                self.locals.clear();
            }
        }
    }
}

/// Visits the statements in functions.
impl<'a> Visitor<'a> for Names<'a> {
    fn visit_suite(&mut self, suite: &'a Suite) {
        let start = self.locals.len();
        walk_suite(self, suite);
        self.locals.truncate(start);
    }

    fn visit_statement(&mut self, statement: &'a Stmt) {
        match statement {
            // A variable can't be used in its own value, so a lambda in there
            // can have a variable of the same name.
            Stmt::Var(node) => {
                walk_statement(self, statement);
                self.declare_local(node.name, "a variable", 0);
            }
            Stmt::Const(node) => {
                walk_statement(self, statement);
                self.declare_local(node.name, "a constant", 0);
            }
            Stmt::For(node) => {
                self.visit_expression(&node.iterable);
                let start = self.locals.len();
                self.declare_local(node.variable, "a loop variable", 0);
                self.visit_suite(&node.body);
                self.locals.truncate(start);
            }
            Stmt::Match(node) => {
                self.visit_expression(&node.subject);
                for item in &node.body {
                    let MatchItem::Branch(branch) = item else {
                        continue;
                    };
                    let start = self.locals.len();
                    for pattern in &branch.patterns {
                        self.visit_expression(pattern);
                    }
                    if let Some(guard) = &branch.guard {
                        self.visit_expression(guard);
                    }
                    self.visit_suite(&branch.body);
                    self.locals.truncate(start);
                }
            }
            _ => walk_statement(self, statement),
        }
    }

    /// Adds parameters. The names around a lambda don't matter, because its
    /// parameters can hide them.
    fn visit_parameters(&mut self, parameters: &'a Parameters) {
        let start = self.locals.len();
        for parameter in &parameters.parameters {
            if let Some(default) = &parameter.default {
                self.visit_expression(default);
            }
            self.declare_local(parameter.name, "a parameter", start);
        }
    }

    fn visit_expression(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Lambda(node) => {
                let start = self.locals.len();
                self.visit_parameters(&node.parameters);
                self.visit_suite(&node.body);
                self.locals.truncate(start);
            }
            Expr::PatternBinding(node) => {
                self.declare_local(node.name, "a pattern variable", 0);
            }
            _ => walk_expression(self, expression),
        }
    }
}
