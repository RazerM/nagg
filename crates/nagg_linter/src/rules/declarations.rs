use std::collections::HashMap;

use nagg_ast::visitor::{Visitor, walk_arguments, walk_expression, walk_statement, walk_suite};
use nagg_ast::{
    DictionaryStyle, Expr, Identifier, MatchItem, Module, Parameters, Property, PropertyKind,
    Ranged, Stmt, StmtEnum, Suite, TextRange,
};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn check_declarations(checker: &mut Checker, module: &Module) {
    let rules = [
        Rule::DuplicatedName,
        Rule::UnusedArgument,
        Rule::UnusedVariable,
    ];
    if !rules.iter().any(|rule| checker.is_enabled(*rule)) {
        return;
    }
    let mut names = Names {
        checker,
        locals: Vec::new(),
        visible: HashMap::new(),
        bindings: Vec::new(),
    };
    names.visit_class_body(&module.body);
}

/// A name and what it was declared as.
#[derive(Clone, Copy)]
struct Declaration {
    range: TextRange,
    description: &'static str,
}

struct Local {
    declaration: Declaration,
    shadowed: Option<usize>,
    /// Cleared on the first use. Some declarations only hide other names.
    unused: Option<Rule>,
}

struct Names<'a, 'src> {
    checker: &'a mut Checker<'src>,
    /// Locals in the current block and its parents, in declaration order.
    locals: Vec<Local>,
    /// Index of the innermost declaration of each name in `locals`.
    visible: HashMap<&'src str, usize>,
    bindings: Vec<Identifier>,
}

impl<'src> Names<'_, 'src> {
    fn report_duplicate(&mut self, identifier: Identifier, first: Declaration) {
        if self.checker.is_enabled(Rule::DuplicatedName) {
            let name = identifier.text(self.checker.source);
            let line = self.checker.line_index().line(first.range.start());
            self.checker.report(
                Rule::DuplicatedName,
                format!(
                    "`{name}` is already the name of {} on line {line}",
                    first.description
                ),
                identifier.range(),
            );
        }
    }

    /// Adds a local name, and reports it if `self.locals[start..]` has it.
    fn declare_local(
        &mut self,
        identifier: Identifier,
        description: &'static str,
        start: usize,
        mut unused: Option<Rule>,
    ) {
        let name = identifier.text(self.checker.source);
        let shadowed = self.visible.insert(name, self.locals.len());
        if let Some(index) = shadowed
            && index >= start
        {
            self.report_duplicate(identifier, self.locals[index].declaration);
            // A reference to a duplicated name is ambiguous.
            self.locals[index].unused = None;
            unused = None;
        }
        self.locals.push(Local {
            declaration: Declaration {
                range: identifier.range,
                description,
            },
            shadowed,
            unused,
        });
    }

    fn leave_scope(&mut self, start: usize) {
        for local in self.locals.drain(start..).rev() {
            let range = local.declaration.range;
            let name = &self.checker.source[range];
            if let Some(index) = local.shadowed {
                self.visible.insert(name, index);
            } else {
                self.visible.remove(name);
            }
            if let Some(rule) = local.unused
                && self.checker.is_enabled(rule)
                && !name.starts_with('_')
            {
                let kind = if rule == Rule::UnusedArgument {
                    "function argument"
                } else {
                    "variable"
                };
                self.checker
                    .report(rule, format!("Unused {kind} `{name}`"), range);
            }
        }
    }

    fn declare_member(
        &mut self,
        members: &mut HashMap<&'src str, Declaration>,
        identifier: Identifier,
        description: &'static str,
    ) {
        let declaration = Declaration {
            range: identifier.range,
            description,
        };
        let first = *members
            .entry(identifier.text(self.checker.source))
            .or_insert(declaration);
        if first.range != identifier.range {
            self.report_duplicate(identifier, first);
        }
    }

    fn visit_class_body(&mut self, body: &[Stmt]) {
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
                        self.declare_parameters(parameters, None);
                        self.leave_scope(0);
                    }
                    (node.name, "a signal")
                }
                Stmt::Function(node) => {
                    let unused = node.body.as_ref().map(|_| Rule::UnusedArgument);
                    self.declare_parameters(&node.parameters, unused);
                    if let Some(body) = &node.body {
                        self.visit_suite(body);
                    }
                    self.leave_scope(0);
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
    fn visit_enum(&mut self, node: &StmtEnum, members: &mut HashMap<&'src str, Declaration>) {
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

    fn visit_property(&mut self, property: &Property) {
        if let PropertyKind::Accessors(accessors) = &property.kind {
            for accessor in accessors {
                if let Some(parameter) = accessor.parameter {
                    self.declare_local(parameter, "a parameter", 0, None);
                }
                self.visit_suite(&accessor.body);
                self.leave_scope(0);
            }
        }
    }

    /// A lambda parameter can hide an outer name, but only after its default.
    fn declare_parameters(&mut self, parameters: &Parameters, unused: Option<Rule>) {
        let start = self.locals.len();
        for parameter in &parameters.parameters {
            if let Some(default) = &parameter.default {
                self.visit_expression(default);
            }
            self.declare_local(parameter.name, "a parameter", start, unused);
        }
    }
}

/// Visits the statements in functions.
impl<'a> Visitor<'a> for Names<'_, '_> {
    fn visit_suite(&mut self, suite: &'a Suite) {
        let start = self.locals.len();
        walk_suite(self, suite);
        self.leave_scope(start);
    }

    fn visit_statement(&mut self, statement: &'a Stmt) {
        match statement {
            // A variable can't be used in its own value, so a lambda in there
            // can have a variable of the same name.
            Stmt::Var(node) => {
                walk_statement(self, statement);
                self.declare_local(node.name, "a variable", 0, Some(Rule::UnusedVariable));
            }
            Stmt::Const(node) => {
                walk_statement(self, statement);
                self.declare_local(node.name, "a constant", 0, None);
            }
            Stmt::For(node) => {
                self.visit_expression(&node.iterable);
                let start = self.locals.len();
                self.declare_local(node.variable, "a loop variable", 0, None);
                self.visit_suite(&node.body);
                self.leave_scope(start);
            }
            Stmt::Match(node) => {
                self.visit_expression(&node.subject);
                for item in &node.body {
                    let MatchItem::Branch(branch) = item else {
                        continue;
                    };
                    let start = self.locals.len();
                    let first_binding = self.bindings.len();
                    for pattern in &branch.patterns {
                        self.visit_expression(pattern);
                    }
                    // A binding is visible in the guard and body, but even a
                    // name later in the same pattern refers to an outer scope.
                    for index in first_binding..self.bindings.len() {
                        self.declare_local(
                            self.bindings[index],
                            "a pattern variable",
                            0,
                            Some(Rule::UnusedVariable),
                        );
                    }
                    self.bindings.truncate(first_binding);
                    if let Some(guard) = &branch.guard {
                        self.visit_expression(guard);
                    }
                    self.visit_suite(&branch.body);
                    self.leave_scope(start);
                }
            }
            _ => walk_statement(self, statement),
        }
    }

    fn visit_expression(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Name(name) => {
                if let Some(&index) = self.visible.get(name.text(self.checker.source)) {
                    self.locals[index].unused = None;
                }
            }
            // A bare call names a function. Calling a local Callable requires
            // `callback.call()`, where the receiver is a use.
            Expr::Call(node) if matches!(node.callee.without_parentheses(), Expr::Name(_)) => {
                walk_arguments(self, &node.arguments);
            }
            // The keys in `{key = value}` are strings.
            Expr::Dictionary(node) if node.style == DictionaryStyle::Equal => {
                for value in node.entries.iter().filter_map(|entry| entry.value.as_ref()) {
                    self.visit_expression(value);
                }
            }
            Expr::Lambda(node) => {
                let start = self.locals.len();
                self.declare_parameters(&node.parameters, None);
                self.visit_suite(&node.body);
                self.leave_scope(start);
            }
            Expr::PatternBinding(node) => self.bindings.push(node.name),
            _ => walk_expression(self, expression),
        }
    }
}
