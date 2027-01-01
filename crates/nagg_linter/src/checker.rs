use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::Path;

use nagg_ast::visitor::{Visitor, string_ranges, walk_expression, walk_parameters, walk_statement};
use nagg_ast::{
    Expr, Identifier, Module, Parameter, Parameters, PropertyKind, Ranged, Stmt, Suite, TextRange,
    TextSize, TypeAnnotation,
};
use nagg_source_file::LineIndex;

use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::rules;
use crate::rules::names_in_scope::NameOccurrences;
use crate::{Fix, Rule, Settings};

pub(crate) struct Checker<'a> {
    pub(crate) source: &'a str,
    pub(crate) path: Option<&'a Path>,
    pub(crate) settings: &'a Settings,
    module: &'a Module,
    line_index: &'a LineIndex,
    /// Every name in the script, for rules that look for uses.
    pub(crate) names: NameOccurrences<'a>,
    /// Range of the enclosing function declaration, including its parameters.
    pub(crate) function: Option<TextRange>,
    /// Whether the visitor is in a function, lambda or accessor.
    is_in_function: bool,
    /// Whether the visitor is in the body of a loop in the same function.
    is_in_loop: bool,
    /// String declarations and any variables that can shadow them.
    bindings: Vec<(Identifier, bool)>,
    /// A mutation can affect more than one enclosing loop.
    pub(crate) reported_mutations: HashSet<TextRange>,
    /// Start offsets of operands whose operators bind more tightly than `not`.
    pub(crate) tight_operands: Vec<TextSize>,
    /// Strings that can span several lines, once a rule needs them.
    strings: OnceCell<Vec<TextRange>>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Checker<'a> {
    pub(crate) fn new(
        source: &'a str,
        path: Option<&'a Path>,
        module: &'a Module,
        line_index: &'a LineIndex,
        settings: &'a Settings,
    ) -> Self {
        Self {
            source,
            path,
            settings,
            module,
            line_index,
            names: NameOccurrences::default(),
            function: None,
            is_in_function: false,
            is_in_loop: false,
            bindings: Vec::new(),
            reported_mutations: HashSet::new(),
            tight_operands: Vec::new(),
            strings: OnceCell::new(),
            diagnostics: Vec::new(),
        }
    }

    pub(crate) fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics
    }

    pub(crate) fn is_enabled(&self, rule: Rule) -> bool {
        self.settings.is_enabled(rule)
    }

    fn bind(&mut self, name: Identifier, annotation: Option<TypeAnnotation>, value: Option<&Expr>) {
        if !self.is_enabled(Rule::LoopMutation) {
            return;
        }
        let is_string = match annotation {
            Some(TypeAnnotation::Explicit(hint)) => &self.source[hint.range] == "String",
            Some(TypeAnnotation::Inferred) => {
                matches!(value.map(Expr::without_parentheses), Some(Expr::String(_)))
            }
            None => false,
        };
        if is_string || !self.bindings.is_empty() {
            self.bindings.push((name, is_string));
        }
    }

    pub(crate) fn is_string_variable(&self, name: &str) -> bool {
        self.bindings
            .iter()
            .rev()
            .find(|(identifier, _)| identifier.text(self.source) == name)
            .is_some_and(|(_, is_string)| *is_string)
    }

    pub(crate) fn report(&mut self, rule: Rule, message: impl Into<String>, range: TextRange) {
        self.report_with_fix(rule, message, range, None);
    }

    pub(crate) fn report_with_fix(
        &mut self,
        rule: Rule,
        message: impl Into<String>,
        range: TextRange,
        fix: Option<Fix>,
    ) {
        self.diagnostics.push(Diagnostic {
            kind: DiagnosticKind::Rule(rule),
            message: message.into(),
            range,
            line: self.line_index.line(range.start()),
            fix,
        });
    }

    pub(crate) fn line_index(&self) -> &'a LineIndex {
        self.line_index
    }

    /// Whether a string continues from before `offset` to after it.
    pub(crate) fn is_in_string(&self, offset: TextSize) -> bool {
        let strings = self.strings.get_or_init(|| string_ranges(self.module));
        is_in_string(strings, offset)
    }

    /// Whether a statement starts at the beginning of a line. Otherwise it can
    /// be part of a one-line block, such as the second `if` in
    /// `if a: if b: return`. A line can also continue after comments and blank
    /// lines.
    pub(crate) fn starts_line(&self, statement: TextSize) -> bool {
        let line_index = self.line_index();
        let line = line_index.line(statement);
        let line_start = line_index.line_start(line);
        let previous_code = (1..line).rev().find_map(|line| {
            let text = &self.source[line_index.line_range(line)];
            let is_skipped = matches!(text.trim_start().bytes().next(), None | Some(b'#'))
                && !self.is_in_string(line_index.line_start(line));
            (!is_skipped).then(|| text.trim_end_matches(['\r', '\n']))
        });
        self.source[TextRange::new(line_start, statement)]
            .trim()
            .is_empty()
            && !previous_code.is_some_and(|line| line.ends_with('\\'))
    }

    pub(crate) fn check_module(&mut self) {
        let module = self.module;
        let needs_names = [
            Rule::SignalAsString,
            Rule::UnusedArgument,
            Rule::UnusedVariable,
        ];
        if needs_names.iter().any(|rule| self.is_enabled(*rule)) {
            self.names = NameOccurrences::from_module(module, self.source);
        }
        rules::duplicated_load::duplicated_load(self, module);
        rules::declarations::check_declarations(self, module);
        rules::annotations::annotations(self, module);
        rules::misplaced_extends::script_extends(self, module);
        rules::max_public_methods::max_public_methods(self, None, &module.body);
        rules::class_definitions_order::class_definitions_order(self, None, &module.body);
        rules::shadowed_class::shadowed_class(self, &module.body);
        rules::missing_preload::missing_preload(self, module);
        self.check_body(&module.body);
        for statement in &module.body {
            self.visit_statement(statement);
        }
    }

    /// Rules for a list of statements, whether they belong to a class, a
    /// function or a block.
    fn check_body(&mut self, body: &'a [Stmt]) {
        rules::unnecessary_pass::unnecessary_pass(self, body);
        rules::no_else_return::no_else_return(self, body);
        rules::needless_bool::needless_bool(self, body);
        rules::unreachable_code::unreachable_code(self, body);
        rules::unchecked_open::unchecked_variables(self, body);
    }

    /// Visits the body of something that has its own variables.
    fn visit_scope(&mut self, range: TextRange, parameters: &[Parameter], body: &'a Suite) {
        rules::unused_variable::unused_variable(self, range, body);
        let outer = self.bindings.len();
        for parameter in parameters {
            self.bind(
                parameter.name,
                parameter.annotation,
                parameter.default.as_ref(),
            );
        }
        let was_in_function = std::mem::replace(&mut self.is_in_function, true);
        let was_in_loop = std::mem::replace(&mut self.is_in_loop, false);
        self.visit_suite(body);
        self.bindings.truncate(outer);
        self.is_in_function = was_in_function;
        self.is_in_loop = was_in_loop;
    }

    fn visit_loop_body(&mut self, body: &'a Suite) {
        let was_in_loop = std::mem::replace(&mut self.is_in_loop, true);
        self.visit_suite(body);
        self.is_in_loop = was_in_loop;
    }
}

pub(crate) fn is_in_string(strings: &[TextRange], offset: TextSize) -> bool {
    strings
        .iter()
        .any(|string| string.start() < offset && offset < string.end())
}

impl<'a> Visitor<'a> for Checker<'a> {
    fn visit_suite(&mut self, suite: &'a Suite) {
        let outer = self.bindings.len();
        self.check_body(&suite.body);
        for statement in &suite.body {
            self.visit_statement(statement);
        }
        self.bindings.truncate(outer);
    }

    fn visit_statement(&mut self, statement: &'a Stmt) {
        rules::names::statement_names(self, statement, self.is_in_function);
        match statement {
            Stmt::Expr(node) if self.is_in_function => {
                rules::expression_not_assigned::expression_not_assigned(self, &node.value);
            }
            Stmt::Break(_) | Stmt::Continue(_) if !self.is_in_loop => {
                rules::not_in_loop::not_in_loop(self, statement);
            }
            Stmt::While(node) => {
                self.visit_expression(&node.test);
                self.visit_loop_body(&node.body);
                return;
            }
            Stmt::For(node) => {
                rules::loop_mutation::loop_mutation(self, node);
                self.visit_expression(&node.iterable);
                let outer = self.bindings.len();
                self.bind(
                    node.variable,
                    node.type_hint.map(TypeAnnotation::Explicit),
                    None,
                );
                self.visit_loop_body(&node.body);
                self.bindings.truncate(outer);
                return;
            }
            Stmt::If(node) => rules::no_elif_return::no_elif_return(self, node),
            Stmt::Class(node) => {
                rules::misplaced_extends::inner_class_extends(self, node);
                rules::shadowed_class::shadowed_class(self, &node.body.body);
                let name = Some(node.name);
                rules::max_public_methods::max_public_methods(self, name, &node.body.body);
                rules::class_definitions_order::class_definitions_order(
                    self,
                    name,
                    &node.body.body,
                );
            }
            Stmt::Var(node) => {
                if let Some(value) = &node.value {
                    self.visit_expression(value);
                }
                self.bind(node.name, node.annotation, node.value.as_ref());
                if let Some(property) = &node.property
                    && let PropertyKind::Accessors(accessors) = &property.kind
                {
                    for accessor in accessors {
                        self.visit_scope(accessor.range, &[], &accessor.body);
                    }
                }
                return;
            }
            Stmt::Function(node) => {
                rules::function_arguments_number::function_arguments_number(self, node);
                rules::max_returns::max_returns(self, node);
                rules::unused_argument::unused_argument(self, node);
                self.function = Some(node.range);
                self.visit_parameters(&node.parameters);
                if let Some(body) = &node.body {
                    self.visit_scope(node.range, &node.parameters.parameters, body);
                }
                self.function = None;
                return;
            }
            _ => {}
        }
        walk_statement(self, statement);
    }

    fn visit_parameters(&mut self, parameters: &'a Parameters) {
        rules::names::parameter_names(self, parameters);
        walk_parameters(self, parameters);
    }

    fn visit_expression(&mut self, expression: &'a Expr) {
        rules::negated_test::find_tight_operands(self, expression);
        match expression {
            Expr::Call(node) => {
                rules::assert_with_effect::assert_with_effect(self, node);
                rules::print_call::print_call(self, node);
                rules::signal_as_string::signal_as_string(self, node);
            }
            Expr::Attribute(node) => rules::unchecked_open::unchecked_call(self, node),
            Expr::Unary(node) => rules::negated_test::negated_test(self, node),
            Expr::Binary(node) => {
                rules::comparison_with_itself::comparison_with_itself(self, node);
                rules::unnecessary_keys::unnecessary_keys(self, node);
            }
            Expr::Lambda(node) => {
                self.visit_parameters(&node.parameters);
                self.visit_scope(node.range(), &node.parameters.parameters, &node.body);
                return;
            }
            _ => {}
        }
        walk_expression(self, expression);
    }
}
