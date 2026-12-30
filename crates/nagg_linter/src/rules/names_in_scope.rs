//! Every name in a script, for finding declarations without uses.

use std::collections::HashMap;

use nagg_ast::visitor::{Visitor, walk_expression, walk_module, walk_statement};
use nagg_ast::{
    DictionaryStyle, Expr, ExprGetNode, Identifier, Module, NodePathPart, Parameters, PropertyKind,
    Stmt,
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
        self.in_range(range)
            .filter(|(_, other)| *other == name)
            .count()
    }

    fn in_range(&self, range: TextRange) -> impl Iterator<Item = &(TextSize, &'src str)> {
        let start = self
            .names
            .partition_point(|(start, _)| *start < range.start());
        self.names[start..]
            .iter()
            .take_while(move |(start, _)| *start < range.end())
    }

    /// Counts down how often each name is declared for its occurrences in
    /// `range`, and removes the names that occur more often.
    pub(crate) fn remove_used(
        &self,
        range: TextRange,
        declarations: &mut HashMap<&'src str, usize>,
    ) {
        if declarations.is_empty() {
            return;
        }
        for (_, name) in self.in_range(range) {
            match declarations.get_mut(name) {
                Some(0) => {
                    declarations.remove(name);
                }
                Some(count) => *count -= 1,
                None => {}
            }
        }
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
                // Can't be a parameter or local variable after `self`.
                let is_member = matches!(
                    &node.value,
                    Expr::Name(name) if name.text(self.source) == "self"
                );
                if !is_member {
                    self.add(node.attribute);
                }
                return;
            }
            Expr::GetNode(node) => self.add_node_path(node),
            Expr::PatternBinding(node) => self.add(node.name),
            // The keys in `{key = value}` are strings.
            Expr::Dictionary(node) if node.style == DictionaryStyle::Equal => {
                for value in node.entries.iter().filter_map(|entry| entry.value.as_ref()) {
                    self.visit_expression(value);
                }
                return;
            }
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
