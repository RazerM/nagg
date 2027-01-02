//! Names that might hide a signal when replacing a string with an identifier.

use nagg_ast::visitor::{Visitor, walk_expression, walk_module, walk_statement};
use nagg_ast::{DictionaryStyle, Expr, Identifier, Module, Parameters, PropertyKind, Stmt};
use text_size::{TextRange, TextSize};

/// The signal fix checks the whole function, including sibling blocks.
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

    pub(crate) fn contains(&self, range: TextRange, name: &str) -> bool {
        let start = self
            .names
            .partition_point(|(start, _)| *start < range.start());
        self.names[start..]
            .iter()
            .take_while(|(start, _)| *start < range.end())
            .any(|(_, other)| *other == name)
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
