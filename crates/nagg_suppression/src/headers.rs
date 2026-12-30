//! Statements without their bodies.

use nagg_ast::visitor::{Visitor, walk_module, walk_property, walk_statement};
use nagg_ast::{
    MatchItem, Module, PropertyKind, Ranged, Stmt, StmtAnnotation, StmtVar, TextRange,
    TypeAnnotation,
};
use text_size::TextSize;

/// Annotations that don't apply to the next statement.
const STANDALONE_ANNOTATIONS: [&str; 8] = [
    "export_category",
    "export_group",
    "export_subgroup",
    "icon",
    "static_unload",
    "tool",
    "warning_ignore_restore",
    "warning_ignore_start",
];

/// A statement, or the part of it before its body. Branches and property
/// accessors have headers as well.
#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub range: TextRange,
    /// Whether this is an annotation for the next statement.
    pub is_annotation: bool,
}

/// Every header, in source order. Formatting a script doesn't change how many
/// there are, only their ranges.
pub fn headers(module: &Module, source: &str) -> Vec<Header> {
    let mut headers = Headers {
        source,
        headers: Vec::new(),
    };
    walk_module(&mut headers, module);
    headers
        .headers
        .sort_by_key(|header| (header.range.start(), std::cmp::Reverse(header.range.end())));
    headers.headers
}

struct Headers<'src> {
    source: &'src str,
    headers: Vec<Header>,
}

impl Headers<'_> {
    fn push(&mut self, start: TextSize, end: TextSize) {
        self.headers.push(Header {
            range: TextRange::new(start, end),
            is_annotation: false,
        });
    }

    fn push_annotation(&mut self, annotation: &StmtAnnotation) {
        let name = annotation.name.text(self.source);
        self.headers.push(Header {
            range: annotation.range,
            is_annotation: !STANDALONE_ANNOTATIONS.contains(&name),
        });
    }
}

impl<'a> Visitor<'a> for Headers<'_> {
    fn visit_statement(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Annotation(annotation) => self.push_annotation(annotation),
            Stmt::Var(variable) => {
                self.push(variable.range.start(), variable_end(variable));
                if let Some(property) = &variable.property {
                    match &property.kind {
                        PropertyKind::Accessors(accessors) => {
                            for accessor in accessors {
                                self.push(accessor.range.start(), accessor.header_end);
                            }
                        }
                        PropertyKind::Delegates { delegates, .. } => {
                            for delegate in delegates {
                                self.push(delegate.range.start(), delegate.range.end());
                            }
                        }
                    }
                    walk_property(self, property);
                }
                if let Some(value) = &variable.value {
                    self.visit_expression(value);
                }
                return;
            }
            Stmt::Class(class) => {
                self.push(class.range.start(), class.header_end);
                // The formatter turns it into a statement in the body.
                if let Some(superclass) = &class.superclass {
                    self.push(superclass.range.start(), superclass.range.end());
                }
            }
            Stmt::Function(function) => self.push(function.range.start(), function.header_end),
            Stmt::If(statement) => {
                for branch in &statement.branches {
                    self.push(branch.range.start(), branch.header_end);
                }
            }
            Stmt::While(statement) => self.push(statement.range.start(), statement.header_end),
            Stmt::For(statement) => self.push(statement.range.start(), statement.header_end),
            Stmt::Match(statement) => {
                self.push(statement.range.start(), statement.header_end);
                for item in &statement.body {
                    match item {
                        MatchItem::Annotation(annotation) => self.push_annotation(annotation),
                        MatchItem::Pass(range) => self.push(range.start(), range.end()),
                        MatchItem::Branch(branch) => {
                            self.push(branch.range.start(), branch.header_end);
                        }
                    }
                }
            }
            _ => self.push(statement.start(), statement.end()),
        }
        walk_statement(self, statement);
    }
}

/// The end of a variable without its property.
fn variable_end(variable: &StmtVar) -> TextSize {
    if variable.property.is_none() {
        return variable.range.end();
    }
    if let Some(value) = &variable.value {
        return value.end();
    }
    match &variable.annotation {
        Some(TypeAnnotation::Explicit(hint)) => hint.range.end(),
        _ => variable.name.range.end(),
    }
}
