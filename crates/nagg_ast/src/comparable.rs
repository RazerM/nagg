//! Compares syntax trees while ignoring how they are written.
//!
//! Two nodes are equivalent if they only differ in whitespace, comments,
//! parentheses that don't affect grouping, trailing commas, string delimiters
//! and letter case in numeric literals.

use crate::{
    AccessorKind, Arguments, DictionaryStyle, Expr, ExprString, Identifier, MatchItem, Module,
    NodePathPart, OperatorKind, Parameters, Property, PropertyKind, Stmt, StmtAnnotation,
    StringKind, Suite, Superclass, TypeAnnotation, TypeHint, can_have_sign,
};

/// Whether two expressions from the same source are equivalent.
pub fn expressions_are_equivalent(left: &Expr, right: &Expr, source: &str) -> bool {
    let mut left_writer = Writer::new(source);
    left_writer.expression(left);
    let mut right_writer = Writer::new(source);
    right_writer.expression(right);
    left_writer.output == right_writer.output
}

/// A script reduced to what it means. Equal values stand for equivalent
/// scripts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparableModule(String);

impl ComparableModule {
    pub fn new(module: &Module, source: &str) -> Self {
        let mut writer = Writer::new(source);
        writer.statements(&module.body);
        Self(writer.output)
    }
}

/// Writes every node as a parenthesised list, so that the nesting of the tree
/// is part of the output.
struct Writer<'src> {
    source: &'src str,
    output: String,
}

impl<'src> Writer<'src> {
    fn new(source: &'src str) -> Self {
        Self {
            source,
            output: String::new(),
        }
    }

    fn node(&mut self, name: &str, write_children: impl FnOnce(&mut Self)) {
        self.output.push('(');
        self.output.push_str(name);
        write_children(self);
        self.output.push(')');
    }

    fn text(&mut self, text: &str) {
        self.output.push(' ');
        self.output.push_str(text);
    }

    fn identifier(&mut self, identifier: Identifier) {
        self.text(identifier.text(self.source));
    }

    fn type_hint(&mut self, type_hint: TypeHint) {
        self.output.push(' ');
        for line in self.source[type_hint.range].lines() {
            let code = line.split('#').next().unwrap_or_default();
            self.output.extend(
                code.chars()
                    .filter(|character| !character.is_whitespace() && *character != '\\'),
            );
        }
    }

    fn type_annotation(&mut self, annotation: Option<TypeAnnotation>) {
        match annotation {
            None => {}
            Some(TypeAnnotation::Inferred) => self.text(":="),
            Some(TypeAnnotation::Explicit(type_hint)) => {
                self.text(":");
                self.type_hint(type_hint);
            }
        }
    }

    fn string(&mut self, string: ExprString) {
        self.output.push_str(match string.kind {
            StringKind::Regular => "\"",
            StringKind::Raw => "r\"",
            StringKind::StringName => "&\"",
            StringKind::NodePath => "^\"",
        });
        // Quotes and backslashes are always escaped, so that the end of the
        // string is clear.
        let mut characters = string.content(self.source).chars();
        while let Some(character) = characters.next() {
            let (character, is_escaped) = match character {
                '\\' if string.kind == StringKind::Raw => ('\\', true),
                '\\' => match characters.next() {
                    Some('\'') => ('\'', false),
                    Some(escaped) => (escaped, true),
                    None => break,
                },
                _ => (character, character == '"'),
            };
            if is_escaped {
                self.output.push('\\');
            }
            self.output.push(character);
        }
        self.output.push('"');
    }

    fn arguments(&mut self, arguments: &Arguments) {
        for argument in &arguments.arguments {
            self.expression(argument);
        }
    }

    fn parameters(&mut self, parameters: &Parameters) {
        self.node("parameters", |writer| {
            for parameter in &parameters.parameters {
                writer.node(if parameter.is_rest { "..." } else { "" }, |writer| {
                    writer.identifier(parameter.name);
                    writer.type_annotation(parameter.annotation);
                    if let Some(default) = &parameter.default {
                        writer.expression(default);
                    }
                });
            }
        });
    }

    fn return_type(&mut self, returns: Option<TypeHint>) {
        if let Some(returns) = returns {
            self.text("->");
            self.type_hint(returns);
        }
    }

    fn operator(&mut self, operator: OperatorKind) {
        self.text(operator.as_str());
    }

    fn expression(&mut self, expression: &Expr) {
        match expression {
            Expr::Name(name) => self.identifier(*name),
            Expr::Number(range) => self.text(&self.source[*range].to_ascii_lowercase()),
            Expr::String(string) => self.string(*string),
            Expr::GetNode(node) => {
                for part in &node.parts {
                    match part {
                        NodePathPart::Token(range) => self.output.push_str(&self.source[*range]),
                        NodePathPart::String(string) => self.string(*string),
                    }
                }
            }
            Expr::Paren(node) => self.expression(&node.expression),
            Expr::Array(node) => self.node("array", |writer| {
                for element in &node.elements {
                    writer.expression(element);
                }
            }),
            Expr::Dictionary(node) => {
                let name = match node.style {
                    DictionaryStyle::Colon => "dictionary:",
                    DictionaryStyle::Equal => "dictionary=",
                };
                self.node(name, |writer| {
                    for entry in &node.entries {
                        writer.node("entry", |writer| {
                            writer.expression(&entry.key);
                            if let Some(value) = &entry.value {
                                writer.expression(value);
                            }
                        });
                    }
                });
            }
            Expr::Call(node) => self.node("call", |writer| {
                writer.expression(&node.callee);
                writer.arguments(&node.arguments);
            }),
            Expr::Attribute(node) => self.node("attribute", |writer| {
                writer.expression(&node.value);
                writer.identifier(node.attribute);
            }),
            Expr::Subscript(node) => self.node("subscript", |writer| {
                writer.expression(&node.value);
                writer.expression(&node.index);
            }),
            Expr::Unary(node) => {
                // `- 1` is a number as well if nothing else applies to it first.
                if let Expr::Number(number) = node.operand
                    && node.operator.kind.is_sign()
                    && can_have_sign(&self.source[number])
                {
                    self.text(node.operator.kind.as_str());
                    self.output
                        .push_str(&self.source[number].to_ascii_lowercase());
                } else {
                    self.node("unary", |writer| {
                        writer.operator(node.operator.kind);
                        writer.expression(&node.operand);
                    });
                }
            }
            Expr::Await(node) => self.node("await", |writer| writer.expression(&node.value)),
            Expr::Binary(node) => self.node("binary", |writer| {
                writer.expression(&node.first);
                for (operator, operand) in &node.rest {
                    writer.operator(operator.kind);
                    writer.expression(operand);
                }
            }),
            Expr::TypeTest(node) => self.node("is", |writer| {
                writer.expression(&node.value);
                for test in &node.tests {
                    writer.text(if test.is_negated { "is not" } else { "is" });
                    writer.type_hint(test.type_hint);
                }
            }),
            Expr::Cast(node) => self.node("as", |writer| {
                writer.expression(&node.value);
                for type_hint in &node.types {
                    writer.type_hint(*type_hint);
                }
            }),
            Expr::Ternary(node) => self.node("if", |writer| {
                writer.expression(&node.body);
                writer.expression(&node.test);
                writer.expression(&node.orelse);
            }),
            Expr::Lambda(node) => self.node("lambda", |writer| {
                if let Some(name) = node.name {
                    writer.identifier(name);
                }
                writer.parameters(&node.parameters);
                writer.return_type(node.returns);
                writer.suite(&node.body);
            }),
            Expr::Assignment(node) => self.node("assignment", |writer| {
                writer.expression(&node.target);
                writer.operator(node.operator.kind);
                writer.expression(&node.value);
            }),
            Expr::PatternBinding(node) => {
                self.node("var", |writer| writer.identifier(node.name));
            }
            Expr::PatternRest(_) => self.text(".."),
            Expr::PatternWildcard(_) => self.text("_"),
        }
    }

    fn statements(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn suite(&mut self, suite: &Suite) {
        self.node("suite", |writer| writer.statements(&suite.body));
    }

    fn annotation(&mut self, annotation: &StmtAnnotation) {
        self.node("@", |writer| {
            writer.identifier(annotation.name);
            if let Some(arguments) = &annotation.arguments {
                writer.node("arguments", |writer| writer.arguments(arguments));
            }
        });
    }

    fn superclass(&mut self, superclass: &Superclass) {
        self.node("extends", |writer| {
            if let Some(path) = superclass.path {
                writer.string(path);
            }
            for name in &superclass.names {
                writer.identifier(*name);
            }
        });
    }

    fn property(&mut self, property: &Property) {
        let kind_name = |kind: AccessorKind| match kind {
            AccessorKind::Get => "get",
            AccessorKind::Set => "set",
        };
        match &property.kind {
            PropertyKind::Delegates { delegates, .. } => {
                for delegate in delegates {
                    self.node(kind_name(delegate.kind), |writer| {
                        writer.identifier(delegate.function);
                    });
                }
            }
            PropertyKind::Accessors(accessors) => {
                for accessor in accessors {
                    self.node(kind_name(accessor.kind), |writer| {
                        if let Some(parameter) = accessor.parameter {
                            writer.identifier(parameter);
                        }
                        writer.suite(&accessor.body);
                    });
                }
            }
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Annotation(node) => self.annotation(node),
            Stmt::Pass(_) => self.node("pass", |_| {}),
            Stmt::Break(_) => self.node("break", |_| {}),
            Stmt::Continue(_) => self.node("continue", |_| {}),
            Stmt::Breakpoint(_) => self.node("breakpoint", |_| {}),
            Stmt::Expr(node) => self.node("expression", |writer| writer.expression(&node.value)),
            Stmt::Return(node) => self.node("return", |writer| {
                if let Some(value) = &node.value {
                    writer.expression(value);
                }
            }),
            Stmt::Var(node) => {
                self.node(
                    if node.is_static { "static var" } else { "var" },
                    |writer| {
                        writer.identifier(node.name);
                        writer.type_annotation(node.annotation);
                        if let Some(value) = &node.value {
                            writer.expression(value);
                        }
                        if let Some(property) = &node.property {
                            writer.property(property);
                        }
                    },
                );
            }
            Stmt::Const(node) => self.node("const", |writer| {
                writer.identifier(node.name);
                writer.type_annotation(node.annotation);
                writer.expression(&node.value);
            }),
            Stmt::Signal(node) => self.node("signal", |writer| {
                writer.identifier(node.name);
                if let Some(parameters) = &node.parameters
                    && !parameters.parameters.is_empty()
                {
                    writer.parameters(parameters);
                }
            }),
            Stmt::Enum(node) => self.node("enum", |writer| {
                if let Some(name) = node.name {
                    writer.identifier(name);
                }
                for element in &node.elements {
                    writer.node("element", |writer| {
                        writer.identifier(element.name);
                        if let Some(value) = &element.value {
                            writer.expression(value);
                        }
                    });
                }
            }),
            Stmt::Extends(node) => self.superclass(&node.superclass),
            Stmt::ClassName(node) => self.node("class_name", |writer| {
                writer.identifier(node.name);
                if let Some(superclass) = &node.superclass {
                    writer.superclass(superclass);
                }
            }),
            // `class A extends B:` means the same as `extends B` at the start
            // of the body.
            Stmt::Class(node) => self.node("class", |writer| {
                writer.identifier(node.name);
                if let Some(superclass) = &node.superclass {
                    writer.superclass(superclass);
                }
                writer.statements(&node.body.body);
            }),
            Stmt::Function(node) => {
                self.node(
                    if node.is_static {
                        "static func"
                    } else {
                        "func"
                    },
                    |writer| {
                        writer.identifier(node.name);
                        writer.parameters(&node.parameters);
                        writer.return_type(node.returns);
                        if let Some(body) = &node.body {
                            writer.suite(body);
                        }
                    },
                );
            }
            Stmt::If(node) => self.node("if", |writer| {
                for branch in &node.branches {
                    writer.node("branch", |writer| {
                        if let Some(test) = &branch.test {
                            writer.expression(test);
                        }
                        writer.suite(&branch.body);
                    });
                }
            }),
            Stmt::While(node) => self.node("while", |writer| {
                writer.expression(&node.test);
                writer.suite(&node.body);
            }),
            Stmt::For(node) => self.node("for", |writer| {
                writer.identifier(node.variable);
                if let Some(type_hint) = node.type_hint {
                    writer.type_hint(type_hint);
                }
                writer.expression(&node.iterable);
                writer.suite(&node.body);
            }),
            Stmt::Match(node) => self.node("match", |writer| {
                writer.expression(&node.subject);
                for item in &node.body {
                    match item {
                        MatchItem::Annotation(annotation) => writer.annotation(annotation),
                        MatchItem::Pass(_) => writer.node("pass", |_| {}),
                        MatchItem::Branch(branch) => writer.node("branch", |writer| {
                            for pattern in &branch.patterns {
                                writer.expression(pattern);
                            }
                            if let Some(guard) = &branch.guard {
                                writer.text("when");
                                writer.expression(guard);
                            }
                            writer.suite(&branch.body);
                        }),
                    }
                }
            }),
        }
    }
}
