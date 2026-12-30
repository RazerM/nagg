//! Preorder traversal of the syntax tree.
//!
//! Override a `visit_*` method to handle a node and call the matching `walk_*`
//! function to continue into its children.

use text_size::TextRange;

use crate::{
    Arguments, Expr, MatchItem, Module, Parameters, Property, PropertyKind, Ranged, Stmt,
    StmtAnnotation, Suite,
};

pub trait Visitor<'ast> {
    fn visit_statement(&mut self, statement: &'ast Stmt) {
        walk_statement(self, statement);
    }

    fn visit_suite(&mut self, suite: &'ast Suite) {
        walk_suite(self, suite);
    }

    fn visit_expression(&mut self, expression: &'ast Expr) {
        walk_expression(self, expression);
    }

    fn visit_parameters(&mut self, parameters: &'ast Parameters) {
        walk_parameters(self, parameters);
    }
}

pub fn walk_module<'ast, V: Visitor<'ast> + ?Sized>(visitor: &mut V, module: &'ast Module) {
    for statement in &module.body {
        visitor.visit_statement(statement);
    }
}

pub fn walk_suite<'ast, V: Visitor<'ast> + ?Sized>(visitor: &mut V, suite: &'ast Suite) {
    for statement in &suite.body {
        visitor.visit_statement(statement);
    }
}

fn walk_annotation<'ast, V: Visitor<'ast> + ?Sized>(
    visitor: &mut V,
    annotation: &'ast StmtAnnotation,
) {
    if let Some(arguments) = &annotation.arguments {
        walk_arguments(visitor, arguments);
    }
}

pub fn walk_arguments<'ast, V: Visitor<'ast> + ?Sized>(
    visitor: &mut V,
    arguments: &'ast Arguments,
) {
    for argument in &arguments.arguments {
        visitor.visit_expression(argument);
    }
}

pub fn walk_parameters<'ast, V: Visitor<'ast> + ?Sized>(
    visitor: &mut V,
    parameters: &'ast Parameters,
) {
    for parameter in &parameters.parameters {
        if let Some(default) = &parameter.default {
            visitor.visit_expression(default);
        }
    }
}

pub fn walk_property<'ast, V: Visitor<'ast> + ?Sized>(visitor: &mut V, property: &'ast Property) {
    if let PropertyKind::Accessors(accessors) = &property.kind {
        for accessor in accessors {
            visitor.visit_suite(&accessor.body);
        }
    }
}

pub fn walk_statement<'ast, V: Visitor<'ast> + ?Sized>(visitor: &mut V, statement: &'ast Stmt) {
    match statement {
        Stmt::Pass(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::Breakpoint(_)
        | Stmt::Extends(_)
        | Stmt::ClassName(_) => {}
        Stmt::Annotation(node) => walk_annotation(visitor, node),
        Stmt::Expr(node) => visitor.visit_expression(&node.value),
        Stmt::Return(node) => {
            if let Some(value) = &node.value {
                visitor.visit_expression(value);
            }
        }
        Stmt::Var(node) => {
            if let Some(value) = &node.value {
                visitor.visit_expression(value);
            }
            if let Some(property) = &node.property {
                walk_property(visitor, property);
            }
        }
        Stmt::Const(node) => visitor.visit_expression(&node.value),
        Stmt::Signal(node) => {
            if let Some(parameters) = &node.parameters {
                visitor.visit_parameters(parameters);
            }
        }
        Stmt::Enum(node) => {
            for element in &node.elements {
                if let Some(value) = &element.value {
                    visitor.visit_expression(value);
                }
            }
        }
        Stmt::Class(node) => visitor.visit_suite(&node.body),
        Stmt::Function(node) => {
            visitor.visit_parameters(&node.parameters);
            if let Some(body) = &node.body {
                visitor.visit_suite(body);
            }
        }
        Stmt::If(node) => {
            for branch in &node.branches {
                if let Some(test) = &branch.test {
                    visitor.visit_expression(test);
                }
                visitor.visit_suite(&branch.body);
            }
        }
        Stmt::While(node) => {
            visitor.visit_expression(&node.test);
            visitor.visit_suite(&node.body);
        }
        Stmt::For(node) => {
            visitor.visit_expression(&node.iterable);
            visitor.visit_suite(&node.body);
        }
        Stmt::Match(node) => {
            visitor.visit_expression(&node.subject);
            for item in &node.body {
                match item {
                    MatchItem::Annotation(annotation) => walk_annotation(visitor, annotation),
                    MatchItem::Pass(_) => {}
                    MatchItem::Branch(branch) => {
                        for pattern in &branch.patterns {
                            visitor.visit_expression(pattern);
                        }
                        if let Some(guard) = &branch.guard {
                            visitor.visit_expression(guard);
                        }
                        visitor.visit_suite(&branch.body);
                    }
                }
            }
        }
    }
}

pub fn walk_expression<'ast, V: Visitor<'ast> + ?Sized>(visitor: &mut V, expression: &'ast Expr) {
    match expression {
        Expr::Name(_)
        | Expr::Number(_)
        | Expr::String(_)
        | Expr::GetNode(_)
        | Expr::PatternBinding(_)
        | Expr::PatternRest(_)
        | Expr::PatternWildcard(_) => {}
        Expr::Paren(node) => visitor.visit_expression(&node.expression),
        Expr::Array(node) => {
            for element in &node.elements {
                visitor.visit_expression(element);
            }
        }
        Expr::Dictionary(node) => {
            for entry in &node.entries {
                visitor.visit_expression(&entry.key);
                if let Some(value) = &entry.value {
                    visitor.visit_expression(value);
                }
            }
        }
        Expr::Call(node) => {
            visitor.visit_expression(&node.callee);
            walk_arguments(visitor, &node.arguments);
        }
        Expr::Attribute(node) => visitor.visit_expression(&node.value),
        Expr::Subscript(node) => {
            visitor.visit_expression(&node.value);
            visitor.visit_expression(&node.index);
        }
        Expr::Unary(node) => visitor.visit_expression(&node.operand),
        Expr::Await(node) => visitor.visit_expression(&node.value),
        Expr::Binary(node) => {
            visitor.visit_expression(&node.first);
            for (_, operand) in &node.rest {
                visitor.visit_expression(operand);
            }
        }
        Expr::TypeTest(node) => visitor.visit_expression(&node.value),
        Expr::Cast(node) => visitor.visit_expression(&node.value),
        Expr::Ternary(node) => {
            visitor.visit_expression(&node.body);
            visitor.visit_expression(&node.test);
            visitor.visit_expression(&node.orelse);
        }
        Expr::Lambda(node) => {
            visitor.visit_parameters(&node.parameters);
            visitor.visit_suite(&node.body);
        }
        Expr::Assignment(node) => {
            visitor.visit_expression(&node.target);
            visitor.visit_expression(&node.value);
        }
    }
}

/// The range of every string, path and node path, which can span several lines.
pub fn string_ranges(module: &Module) -> Vec<TextRange> {
    struct Strings(Vec<TextRange>);

    impl<'a> Visitor<'a> for Strings {
        fn visit_statement(&mut self, statement: &'a Stmt) {
            let superclass = match statement {
                Stmt::Extends(node) => Some(&node.superclass),
                Stmt::ClassName(node) => node.superclass.as_ref(),
                Stmt::Class(node) => node.superclass.as_ref(),
                _ => None,
            };
            self.0
                .extend(superclass.and_then(|superclass| Some(superclass.path?.range)));
            walk_statement(self, statement);
        }

        fn visit_expression(&mut self, expression: &'a Expr) {
            if let Expr::String(_) | Expr::GetNode(_) = expression {
                self.0.push(expression.range());
            }
            walk_expression(self, expression);
        }
    }

    let mut strings = Strings(Vec::new());
    walk_module(&mut strings, module);
    strings.0
}
