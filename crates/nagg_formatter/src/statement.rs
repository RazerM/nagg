use nagg_ast::{
    AccessorKind, Expr, IfBranch, MatchBranch, MatchItem, Module, Property, PropertyAccessor,
    PropertyKind, Ranged, Stmt, StmtClass, StmtEnum, StmtFunction, StmtMatch, StmtSignal, StmtVar,
    Suite, Superclass, TextRange, TextSize, TypeAnnotation,
};

use crate::block::{BlockItem, BlockScope};
use crate::formatter::{Formatter, Suffix};
use crate::links::is_attribute_chain;
use crate::list::{Brackets, last_character};

impl Formatter<'_> {
    pub(crate) fn module(&mut self, module: &Module) {
        self.block(&class_items(None, &module.body), BlockScope::Script, None);
    }

    /// Writes an item on the current line. Returns its last source line,
    /// including comments that belong to it.
    pub(crate) fn item(&mut self, item: &BlockItem) -> usize {
        match item {
            BlockItem::Statement(statement) => self.statement(statement),
            BlockItem::Superclass(superclass) => {
                self.write("extends ");
                self.superclass(superclass);
                self.line(superclass.range.end())
            }
            BlockItem::Property { .. } => unreachable!("properties don't start on a current line"),
            BlockItem::Delegate { delegate, is_last } => {
                let name = accessor_name(delegate.kind);
                self.token(delegate.range.start(), name);
                self.write(" = ");
                self.source_token(delegate.function.range);
                if !is_last {
                    self.write(",");
                }
                self.line(delegate.range.end())
            }
            BlockItem::Accessor(accessor) => self.accessor(accessor),
            BlockItem::MatchAnnotation(annotation) => {
                self.annotation(annotation);
                self.line(annotation.range.end())
            }
            BlockItem::MatchPass(range) => {
                self.source_token(*range);
                self.line(range.end())
            }
            BlockItem::MatchBranch(branch) => self.match_branch(branch),
        }
    }

    fn statement(&mut self, statement: &Stmt) -> usize {
        match statement {
            Stmt::Class(class) => self.class(class),
            Stmt::Function(function) => self.function(function),
            Stmt::If(if_statement) => {
                let ends_lambda = self.ends_lambda;
                let mut last_line = 0;
                for (index, branch) in if_statement.branches.iter().enumerate() {
                    self.ends_lambda = ends_lambda && index + 1 == if_statement.branches.len();
                    if index > 0 {
                        self.write_gap_between(last_line, self.line(branch.range.start()));
                        self.start_statement();
                    }
                    last_line = self.if_branch(branch, index);
                }
                last_line
            }
            Stmt::While(while_statement) => {
                self.token(while_statement.range.start(), "while ");
                self.branch(
                    &while_statement.test,
                    TextRange::new(while_statement.range.start(), while_statement.header_end),
                    &while_statement.body,
                )
            }
            Stmt::For(for_statement) => {
                self.token(for_statement.range.start(), "for ");
                self.source_token(for_statement.variable.range);
                if let Some(type_hint) = for_statement.type_hint {
                    self.write(": ");
                    self.type_hint(type_hint);
                }
                self.write(" in ");
                self.branch(
                    &for_statement.iterable,
                    TextRange::new(for_statement.range.start(), for_statement.header_end),
                    &for_statement.body,
                )
            }
            Stmt::Match(match_statement) => self.match_statement(match_statement),
            _ => {
                self.simple_statement(statement);
                let end = match statement {
                    // The property is an item of its own.
                    Stmt::Var(variable) if variable.property.is_some() => {
                        end_of_declaration(variable)
                    }
                    _ => statement.end(),
                };
                let last_line = self.line(end);
                match self.output.last_lambda_comment() {
                    Some(comment) => last_line.max(self.comments.line(comment)),
                    None => last_line,
                }
            }
        }
    }

    pub(crate) fn simple_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Annotation(annotation) => self.annotation(annotation),
            Stmt::Pass(range)
            | Stmt::Break(range)
            | Stmt::Continue(range)
            | Stmt::Breakpoint(range) => self.source_token(*range),
            Stmt::Expr(statement) => {
                let suffix = Suffix {
                    is_bare_statement: is_attribute_chain(&statement.value),
                    ..Suffix::default()
                };
                self.standalone_expression(&statement.value, suffix);
            }
            Stmt::Return(statement) => {
                self.token(statement.range.start(), "return");
                if let Some(value) = &statement.value {
                    self.write(" ");
                    self.standalone_expression(value, Suffix::default());
                }
            }
            Stmt::Var(variable) => self.variable(variable),
            Stmt::Const(constant) => {
                self.token(constant.range.start(), "const ");
                self.source_token(constant.name.range);
                self.type_and_equal(constant.annotation, true);
                self.standalone_expression(&constant.value, Suffix::default());
            }
            Stmt::Signal(signal) => self.signal(signal),
            Stmt::Enum(enumeration) => self.enumeration(enumeration),
            Stmt::Extends(extends) => {
                self.token(extends.range.start(), "extends ");
                self.superclass(&extends.superclass);
            }
            Stmt::ClassName(class_name) => {
                self.token(class_name.range.start(), "class_name ");
                self.source_token(class_name.name.range);
                if let Some(superclass) = &class_name.superclass {
                    self.write(" extends ");
                    self.superclass(superclass);
                }
            }
            Stmt::Class(_)
            | Stmt::Function(_)
            | Stmt::If(_)
            | Stmt::While(_)
            | Stmt::For(_)
            | Stmt::Match(_) => unreachable!("statements with a body aren't simple"),
        }
    }

    fn superclass(&mut self, superclass: &Superclass) {
        let mut separator = "";
        if let Some(path) = superclass.path {
            self.string(&path);
            separator = ".";
        }
        for name in &superclass.names {
            self.write(separator);
            self.source_token(name.range);
            separator = ".";
        }
    }

    fn variable(&mut self, variable: &StmtVar) {
        self.token(
            variable.range.start(),
            if variable.is_static {
                "static var "
            } else {
                "var "
            },
        );
        self.source_token(variable.name.range);
        self.type_and_equal(variable.annotation, variable.value.is_some());
        if let Some(value) = &variable.value {
            if variable.property.is_some() && matches!(value.without_parentheses(), Expr::Lambda(_))
            {
                self.header_expression(value);
            } else {
                self.standalone_expression(value, Suffix::default());
            }
        }
        if variable.property.is_some() {
            self.write(":");
        }
    }

    fn signal(&mut self, signal: &StmtSignal) {
        self.token(signal.range.start(), "signal ");
        self.source_token(signal.name.range);
        if let Some(parameters) = &signal.parameters
            && (!parameters.parameters.is_empty()
                || self.comments.has_own_line_in(parameters.range))
        {
            self.parameters(parameters, Suffix::default());
        }
    }

    fn enumeration(&mut self, enumeration: &StmtEnum) {
        self.token(enumeration.range.start(), "enum ");
        if let Some(name) = enumeration.name {
            self.source_token(name.range);
            self.write(" ");
        }

        let mut brackets = Brackets::braces(enumeration.body_range, enumeration.has_trailing_comma);
        // Godot shows these comments in the documentation of the element on
        // their line.
        brackets.is_split |= enumeration.elements.first().is_some_and(|first| {
            let elements = TextRange::new(first.start(), enumeration.body_range.end());
            self.comments.has_documentation_in(elements)
        }) || self.comments.has_suppression_in(enumeration.body_range);
        let has_padding = !enumeration.elements.is_empty() && !brackets.is_split;
        let fits_with_padding = has_padding
            && self.try_flat(enumeration.body_range, 0, |formatter| {
                formatter.token(enumeration.body_range.start(), "{ ");
                for (index, element) in enumeration.elements.iter().enumerate() {
                    if index > 0 {
                        formatter.write(", ");
                    }
                    formatter.enum_element(element, Suffix::default());
                }
                formatter.write(" ");
                formatter.token(last_character(enumeration.body_range), "}");
            });
        if !fits_with_padding {
            self.list(
                brackets,
                &enumeration.elements,
                Suffix::default(),
                Self::enum_element,
            );
        }
    }

    fn class(&mut self, class: &StmtClass) -> usize {
        self.token(class.range.start(), "class ");
        self.source_token(class.name.range);
        // The superclass is written after the `:` but precedes it in the source.
        self.write(":");
        let header = TextRange::new(class.range.start(), class.header_end);
        let comment = self.comments.first_after(class.header_end);
        if class.superclass.is_some()
            && comment < self.comments.len()
            && self.comments.line(comment) == self.line(class.header_end)
            && self.comments.range(comment).start() < class.body.start()
        {
            // It would follow the superclass into the body.
            let line = self.output.current_line();
            self.output.move_comment(comment, line);
        }
        let items = class_items(class.superclass.as_ref(), &class.body.body);
        self.in_block(|formatter| formatter.block(&items, BlockScope::Class, Some(header)))
    }

    fn function(&mut self, function: &StmtFunction) -> usize {
        self.token(
            function.range.start(),
            if function.is_static {
                "static func "
            } else {
                "func "
            },
        );
        self.source_token(function.name.range);
        let suffix_width =
            self.return_type_width(function.returns) + usize::from(function.body.is_some());
        self.parameters(&function.parameters, Suffix::of_width(suffix_width));
        self.return_type(function.returns);
        match &function.body {
            Some(body) => {
                let header = TextRange::new(function.range.start(), function.header_end);
                self.suite(header, body)
            }
            None => self.line(function.range.end()),
        }
    }

    fn if_branch(&mut self, branch: &IfBranch, index: usize) -> usize {
        let header = TextRange::new(branch.range.start(), branch.header_end);
        if let Some(test) = &branch.test {
            let keyword = if index == 0 { "if " } else { "elif " };
            self.token(branch.range.start(), keyword);
            self.branch(test, header, &branch.body)
        } else {
            self.token(branch.range.start(), "else");
            self.suite(header, &branch.body)
        }
    }

    fn branch(&mut self, test: &Expr, header: TextRange, body: &Suite) -> usize {
        self.header_expression(test);
        self.suite(header, body)
    }

    fn suite(&mut self, header: TextRange, body: &Suite) -> usize {
        self.token(last_character(header), ":");
        let items: Vec<BlockItem> = body.body.iter().map(BlockItem::Statement).collect();
        self.in_block(|formatter| formatter.block(&items, BlockScope::Function, Some(header)))
    }

    fn match_statement(&mut self, statement: &StmtMatch) -> usize {
        self.token(statement.range.start(), "match ");
        self.header_expression(&statement.subject);
        self.token(statement.header_end - TextSize::new(1), ":");
        let items: Vec<BlockItem> = statement
            .body
            .iter()
            .map(|item| match item {
                MatchItem::Annotation(annotation) => BlockItem::MatchAnnotation(annotation),
                MatchItem::Pass(range) => BlockItem::MatchPass(*range),
                MatchItem::Branch(branch) => BlockItem::MatchBranch(branch),
            })
            .collect();
        let header = TextRange::new(statement.range.start(), statement.header_end);
        let last_line =
            self.in_block(|formatter| formatter.block(&items, BlockScope::Function, Some(header)));
        self.end_match();
        last_line
    }

    fn match_branch(&mut self, branch: &MatchBranch) -> usize {
        self.in_pattern = true;
        match branch.patterns.as_slice() {
            [pattern] if branch.guard.is_none() => {
                self.expression(pattern, Suffix::of_width(1));
            }
            patterns => {
                for (index, pattern) in patterns.iter().enumerate() {
                    if index > 0 {
                        self.write(", ");
                    }
                    self.forced_flat(pattern);
                }
            }
        }
        self.in_pattern = false;
        if let Some(guard) = &branch.guard {
            self.write(" when ");
            self.header_expression(guard);
        }
        let header = TextRange::new(branch.range.start(), branch.header_end);
        self.suite(header, &branch.body)
    }

    /// Writes what follows the `:` of a variable, starting on a new line.
    pub(crate) fn property(&mut self, property: &Property, variable: TextRange) -> usize {
        let items: Vec<BlockItem> = match &property.kind {
            PropertyKind::Delegates { delegates, .. } => delegates
                .iter()
                .enumerate()
                .map(|(index, delegate)| BlockItem::Delegate {
                    delegate,
                    is_last: index + 1 == delegates.len(),
                })
                .collect(),
            PropertyKind::Accessors(accessors) => {
                accessors.iter().map(BlockItem::Accessor).collect()
            }
        };
        self.in_block(|formatter| formatter.block(&items, BlockScope::Class, Some(variable)))
    }

    fn accessor(&mut self, accessor: &PropertyAccessor) -> usize {
        self.token(accessor.range.start(), accessor_name(accessor.kind));
        if let Some(parameter) = accessor.parameter {
            self.write("(");
            self.source_token(parameter.range);
            self.write(")");
        } else if accessor.has_parentheses {
            self.write("()");
        }
        let header = TextRange::new(accessor.range.start(), accessor.header_end);
        self.suite(header, &accessor.body)
    }
}

/// End of a variable without its property.
fn end_of_declaration(variable: &StmtVar) -> TextSize {
    match (&variable.value, variable.annotation) {
        (Some(value), _) => value.end(),
        (None, Some(TypeAnnotation::Explicit(type_hint))) => type_hint.end(),
        (None, _) => variable.name.end(),
    }
}

fn accessor_name(kind: AccessorKind) -> &'static str {
    match kind {
        AccessorKind::Get => "get",
        AccessorKind::Set => "set",
    }
}

/// The items of a class body. Properties are separate from their variable.
fn class_items<'a>(superclass: Option<&'a Superclass>, body: &'a [Stmt]) -> Vec<BlockItem<'a>> {
    let mut items = Vec::with_capacity(body.len() + 1);
    items.extend(superclass.map(BlockItem::Superclass));
    for statement in body {
        items.push(BlockItem::Statement(statement));
        if let Stmt::Var(variable) = statement {
            items.extend(
                variable
                    .property
                    .as_ref()
                    .map(|property| BlockItem::Property {
                        property,
                        variable: TextRange::new(variable.start(), end_of_declaration(variable)),
                    }),
            );
        }
    }
    items
}
