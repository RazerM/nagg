use nagg_ast::{Expr, Ranged, Stmt, StmtAnnotation, TextRange, TextSize};

use crate::block::{BlockItem, BlockScope};
use crate::formatter::{Formatter, Suffix};

/// Annotations that never share a line with the next statement.
const STANDALONE_ANNOTATIONS: [&str; 8] = [
    "abstract",
    "export_category",
    "export_group",
    "export_subgroup",
    "icon",
    "tool",
    "warning_ignore_start",
    "warning_ignore_restore",
];

/// Warnings that can apply to the declaration of a class member. An
/// `@warning_ignore` of any other warning stays on a line of its own.
const DECLARATION_WARNINGS: &[&str] = &[
    "unassigned_variable",
    "unassigned_variable_op_assign",
    "unused_parameter",
    "shadowed_global_identifier",
    "shadowed_variable",
    "shadowed_variable_base_class",
    "unreachable_code",
    "unreachable_pattern",
    "standalone_expression",
    "standalone_ternary",
    "incompatible_ternary",
    "untyped_declaration",
    "inferred_declaration",
    "unsafe_property_access",
    "unsafe_method_access",
    "unsafe_cast",
    "unsafe_call_argument",
    "unsafe_void_return",
    "return_value_discarded",
    "static_called_on_instance",
    "redundant_await",
    "assert_always_true",
    "assert_always_false",
    "integer_division",
    "narrowing_conversion",
    "int_as_enum_without_cast",
    "int_as_enum_without_match",
    "enum_variable_without_default",
    "deprecated_keyword",
    "confusable_identifier",
    "confusable_local_declaration",
    "confusable_local_usage",
    "confusable_capture_reassignment",
    "inference_on_variant",
    "native_method_override",
];

impl Formatter<'_> {
    /// Whether an annotation belongs on the line of the statement it precedes.
    pub(crate) fn is_attached(
        &self,
        annotation: &StmtAnnotation,
        next: Option<&BlockItem>,
        scope: BlockScope,
    ) -> bool {
        let name = annotation.name.text(self.source);
        if name == "abstract" {
            return match next {
                Some(BlockItem::Statement(Stmt::Function(function))) => function.body.is_none(),
                Some(BlockItem::Statement(Stmt::ClassName(class_name))) => {
                    class_name.superclass.is_none()
                }
                Some(BlockItem::Statement(Stmt::Class(_))) => true,
                _ => false,
            };
        }
        if STANDALONE_ANNOTATIONS.contains(&name) {
            return false;
        }
        if name != "warning_ignore" {
            return true;
        }
        scope != BlockScope::Function
            && self
                .first_argument(annotation)
                .is_some_and(|warning| DECLARATION_WARNINGS.contains(&warning))
    }

    /// Text of the first argument, without quotes if it is a string.
    fn first_argument(&self, annotation: &StmtAnnotation) -> Option<&str> {
        match annotation.arguments.as_ref()?.arguments.first()? {
            Expr::String(string) => Some(self.source[string.range].trim_matches(['"', '\''])),
            _ => None,
        }
    }

    pub(crate) fn annotation(&mut self, annotation: &StmtAnnotation) {
        self.token(annotation.range.start(), "@");
        self.source_token(annotation.name.range);
        if let Some(arguments) = &annotation.arguments {
            self.arguments(arguments, Suffix::default());
        }
    }

    /// Whether a documentation comment is on the line of `position`.
    fn has_documentation(&self, position: TextSize) -> bool {
        let comment = self.comments.first_after(position);
        comment < self.comments.len()
            && self.comments.line(comment) == self.line(position)
            && self.comments.text(comment).starts_with("##")
    }

    /// Writes an item on a new line, after its annotations. They share its
    /// first line if they fit. Returns the last source line of the item.
    pub(crate) fn annotated_item(
        &mut self,
        annotations: &[&StmtAnnotation],
        item: &BlockItem,
    ) -> usize {
        if let BlockItem::Property { property, variable } = item {
            return self.property(property, *variable);
        }
        let Some(first_annotation) = annotations.first() else {
            self.start_statement();
            return self.item(item);
        };

        let is_abstract = matches!(annotations, [annotation]
            if annotation.name.text(self.source) == "abstract");
        let is_function = matches!(item, BlockItem::Statement(Stmt::Function(_)));
        let range = TextRange::new(first_annotation.start(), item.start());
        // A comment behind an annotation would cover more or, on the same line as
        // documentation, hide it from Godot.
        let has_comment_to_keep = self.comments.has_suppression_in(range)
            || (self.comments.first_after(range.start()) < self.comments.first_after(range.end())
                && self.has_documentation(item.start()));
        if (is_abstract || !is_function)
            && !self.comments.has_own_line_in(range)
            && !has_comment_to_keep
        {
            let checkpoint = self.checkpoint();
            self.start_statement();
            let line = self.output.current_line();
            for annotation in annotations {
                self.try_forced_flat(annotation.range, |formatter| {
                    formatter.annotation(annotation);
                });
                self.write(" ");
            }
            // The layout of the item doesn't depend on its annotations.
            let annotations_length = self.output.line_text(line).len();
            self.output.reset_column();
            let last_line = self.item(item);
            let item_text = &self.output.line_text(line)[annotations_length..];
            let is_function_like =
                item_text.starts_with("func") || item_text.starts_with("static func");
            if self.output.line_width(line) <= self.options.line_length
                && (is_abstract || !is_function_like)
            {
                return last_line;
            }
            self.restore(checkpoint);
        }

        self.start_statement();
        for (index, annotation) in annotations.iter().enumerate() {
            if index > 0 {
                self.break_line();
            }
            self.annotation(annotation);
        }
        self.break_line();
        self.item(item)
    }
}
