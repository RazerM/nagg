//! Every name in a script, for finding declarations without uses.

use nagg_ast::visitor::{Visitor, walk_expression, walk_module, walk_statement};
use nagg_ast::{
    Expr, ExprGetNode, Identifier, Module, NodePathPart, Parameters, PropertyKind, Stmt,
};
use text_size::{TextRange, TextSize};

/// Names sorted by where they are. Types aren't included.
///
/// Attributes, node paths and unrelated declarations count as well, so a
/// declaration can only be reported as unused if its name isn't anywhere else
/// in the scope.
#[derive(Default)]
pub(crate) struct NameOccurrences<'src> {
    names: Vec<(TextSize, &'src str)>,
}

impl<'src> NameOccurrences<'src> {
    pub(crate) fn from_module(module: &Module, source: &'src str) -> Self {
        let mut collector = Collector {
            source,
            names: Vec::new(),
        };
        walk_module(&mut collector, module);
        debug_assert!(collector.names.is_sorted_by_key(|(start, _)| *start));
        Self {
            names: collector.names,
        }
    }

    pub(crate) fn count(&self, range: TextRange, name: &str) -> usize {
        let start = self
            .names
            .partition_point(|(start, _)| *start < range.start());
        self.names[start..]
            .iter()
            .take_while(|(start, _)| *start < range.end())
            .filter(|(_, other)| *other == name)
            .count()
    }
}

/// Visit names in source order so that scope lookups can use binary search.
struct Collector<'src> {
    source: &'src str,
    names: Vec<(TextSize, &'src str)>,
}

impl Collector<'_> {
    fn add(&mut self, identifier: Identifier) {
        self.names
            .push((identifier.range.start(), identifier.text(self.source)));
    }

    /// Adds the node names of a path such as `$Path/To/Node`.
    fn add_node_path(&mut self, node: &ExprGetNode) {
        for part in &node.parts {
            if let NodePathPart::Token(range) = part {
                let text = &self.source[*range];
                if !matches!(text, "$" | "%" | "/") {
                    self.names.push((range.start(), text));
                }
            }
        }
    }
}

impl<'a> Visitor<'a> for Collector<'_> {
    fn visit_statement(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Annotation(node) => self.add(node.name),
            Stmt::Var(node) => {
                self.add(node.name);
                if let Some(value) = &node.value {
                    self.visit_expression(value);
                }
                if let Some(property) = &node.property
                    && let PropertyKind::Accessors(accessors) = &property.kind
                {
                    for accessor in accessors {
                        if let Some(parameter) = accessor.parameter {
                            self.add(parameter);
                        }
                        self.visit_suite(&accessor.body);
                    }
                }
                return;
            }
            Stmt::Const(node) => self.add(node.name),
            Stmt::Function(node) => self.add(node.name),
            Stmt::For(node) => self.add(node.variable),
            _ => {}
        }
        walk_statement(self, statement);
    }

    fn visit_parameters(&mut self, parameters: &'a Parameters) {
        for parameter in &parameters.parameters {
            self.add(parameter.name);
            if let Some(default) = &parameter.default {
                self.visit_expression(default);
            }
        }
    }

    fn visit_expression(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Name(name) => self.add(*name),
            Expr::Attribute(node) => {
                self.visit_expression(&node.value);
                self.add(node.attribute);
                return;
            }
            Expr::GetNode(node) => self.add_node_path(node),
            Expr::PatternBinding(node) => self.add(node.name),
            Expr::Lambda(node) => {
                if let Some(name) = node.name {
                    self.add(name);
                }
            }
            _ => {}
        }
        walk_expression(self, expression);
    }
}
