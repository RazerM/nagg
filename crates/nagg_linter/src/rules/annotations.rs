//! Rules that check whether Godot accepts an annotation: its name, the number of
//! arguments and where it is.
//!
//! Like Godot, this keeps the annotations that wait for the declaration or
//! statement they apply to. `pass` and strings don't take annotations.

use std::ops::RangeInclusive;

use nagg_ast::visitor::{Visitor, walk_statement};
use nagg_ast::{MatchItem, Module, Ranged, Stmt, StmtAnnotation};

use crate::Rule;
use crate::checker::Checker;

/// What an annotation applies to, as a set of bits.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Targets(u8);

impl Targets {
    const NONE: Self = Self(0);
    const SCRIPT: Self = Self(1);
    const CLASS: Self = Self(1 << 1);
    const VARIABLE: Self = Self(1 << 2);
    const CONSTANT: Self = Self(1 << 3);
    const SIGNAL: Self = Self(1 << 4);
    const FUNCTION: Self = Self(1 << 5);
    const STATEMENT: Self = Self(1 << 6);
    /// The annotation stands on its own, such as `@export_group`.
    const STANDALONE: Self = Self(1 << 7);
    const CLASS_LEVEL: Self = Self::CLASS
        .or(Self::VARIABLE)
        .or(Self::CONSTANT)
        .or(Self::SIGNAL)
        .or(Self::FUNCTION);

    const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn has_any(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

#[derive(Clone)]
struct AnnotationInfo {
    targets: Targets,
    arguments: RangeInclusive<usize>,
}

/// The annotations of Godot 4.8, from the constructor of `GDScriptParser`.
fn annotation_info(name: &str) -> Option<AnnotationInfo> {
    const ANY: usize = usize::MAX;
    let (targets, arguments) = match name {
        "tool" | "static_unload" => (Targets::SCRIPT, 0..=0),
        "icon" => (Targets::SCRIPT, 1..=1),
        "abstract" => (
            Targets::SCRIPT.or(Targets::CLASS).or(Targets::FUNCTION),
            0..=0,
        ),
        "onready"
        | "export"
        | "export_color_no_alpha"
        | "export_dir"
        | "export_flags_2d_navigation"
        | "export_flags_2d_physics"
        | "export_flags_2d_render"
        | "export_flags_3d_navigation"
        | "export_flags_3d_physics"
        | "export_flags_3d_render"
        | "export_flags_avoidance"
        | "export_global_dir"
        | "export_storage" => (Targets::VARIABLE, 0..=0),
        "export_exp_easing" | "export_file" | "export_file_path" | "export_global_file"
        | "export_multiline" | "export_node_path" => (Targets::VARIABLE, 0..=ANY),
        "export_enum" | "export_flags" => (Targets::VARIABLE, 1..=ANY),
        "export_range" => (Targets::VARIABLE, 2..=ANY),
        "export_placeholder" => (Targets::VARIABLE, 1..=1),
        "export_tool_button" => (Targets::VARIABLE, 1..=2),
        "export_custom" => (Targets::VARIABLE, 2..=3),
        "export_category" => (Targets::STANDALONE, 1..=1),
        "export_group" | "export_subgroup" => (Targets::STANDALONE, 1..=2),
        "warning_ignore_start" | "warning_ignore_restore" => (Targets::STANDALONE, 1..=ANY),
        "warning_ignore" => (Targets::CLASS_LEVEL.or(Targets::STATEMENT), 1..=ANY),
        "rpc" => (Targets::FUNCTION, 0..=4),
        _ => return None,
    };
    Some(AnnotationInfo { targets, arguments })
}

/// Whether a standalone annotation can be between statements as well.
fn is_warning_region(name: &str) -> bool {
    matches!(name, "warning_ignore_start" | "warning_ignore_restore")
}

pub(crate) fn annotations(checker: &mut Checker, module: &Module) {
    let rules = [
        Rule::UnknownAnnotation,
        Rule::MisplacedAnnotation,
        Rule::AnnotationArgumentsNumber,
        Rule::DuplicatedAnnotation,
    ];
    if !rules.into_iter().any(|rule| checker.is_enabled(rule)) {
        return;
    }
    let mut visitor = AnnotationVisitor {
        source: checker.source,
        pending: Vec::new(),
        problems: Vec::new(),
    };
    visitor.check_script(&module.body);
    for (rule, message, annotation) in visitor.problems {
        if checker.is_enabled(rule) {
            checker.report(rule, message, annotation.range());
        }
    }
}

struct AnnotationVisitor<'a> {
    source: &'a str,
    /// Annotations that wait for what they apply to.
    pending: Vec<(&'a StmtAnnotation, Targets)>,
    problems: Vec<(Rule, String, &'a StmtAnnotation)>,
}

impl<'a> AnnotationVisitor<'a> {
    fn name(&self, annotation: &StmtAnnotation) -> &'a str {
        annotation.name.text(self.source)
    }

    fn report_misplaced(&mut self, annotation: &'a StmtAnnotation, problem: &str) {
        let message = format!("\"@{}\" {problem}", self.name(annotation));
        self.problems
            .push((Rule::MisplacedAnnotation, message, annotation));
    }

    /// Looks up an annotation. Reports it if Godot doesn't have it or if it has
    /// the wrong number of arguments.
    fn targets(&mut self, annotation: &'a StmtAnnotation) -> Option<Targets> {
        let name = self.name(annotation);
        let Some(AnnotationInfo { targets, arguments }) = annotation_info(name) else {
            self.problems.push((
                Rule::UnknownAnnotation,
                format!("Unknown annotation \"@{name}\""),
                annotation,
            ));
            return None;
        };
        let count = annotation
            .arguments
            .as_ref()
            .map_or(0, |arguments| arguments.arguments.len());
        if !arguments.contains(&count) {
            let (minimum, maximum) = arguments.into_inner();
            let (limit, expected) = if minimum == maximum {
                ("", minimum)
            } else if count < minimum {
                ("at least ", minimum)
            } else {
                ("at most ", maximum)
            };
            let noun = if expected == 1 {
                "argument"
            } else {
                "arguments"
            };
            self.problems.push((
                Rule::AnnotationArgumentsNumber,
                format!("\"@{name}\" takes {limit}{expected} {noun}, not {count}"),
                annotation,
            ));
        }
        Some(targets)
    }

    fn apply_pending(&mut self, target: Targets, description: &str) {
        let mut applied = Vec::new();
        for (annotation, targets) in std::mem::take(&mut self.pending) {
            if targets.has_any(target) {
                applied.push(annotation);
            } else {
                self.report_misplaced(annotation, &format!("can't be applied to {description}"));
            }
        }
        self.report_duplicates(&applied);
    }

    fn report_duplicates(&mut self, annotations: &[&'a StmtAnnotation]) {
        for (index, annotation) in annotations.iter().enumerate() {
            let name = self.name(annotation);
            if name == "warning_ignore" {
                continue;
            }
            let conflict = annotations[..index]
                .iter()
                .map(|other| self.name(other))
                .find(|other| {
                    *other == name || (other.starts_with("export") && name.starts_with("export"))
                });
            let message = match conflict {
                None => continue,
                Some(other) if other == name => format!("\"@{name}\" can only be used once"),
                Some(other) => format!("\"@{name}\" can't be used together with \"@{other}\""),
            };
            self.problems
                .push((Rule::DuplicatedAnnotation, message, annotation));
        }
    }

    fn report_unused(&mut self) {
        for (annotation, _) in std::mem::take(&mut self.pending) {
            self.report_misplaced(annotation, "isn't followed by anything it applies to");
        }
    }

    fn check_script(&mut self, body: &'a [Stmt]) {
        // `extends` and `class_name` can follow, and `@tool` is still allowed.
        let mut is_header = true;
        // Annotations that would have to be on the other side of `extends` or
        // `class_name`, if one follows.
        let mut after_header = Vec::new();
        let mut script_annotations = Vec::new();
        for statement in body {
            match statement {
                Stmt::Annotation(annotation) => {
                    let Some(targets) = self.targets(annotation) else {
                        continue;
                    };
                    if targets == Targets::SCRIPT {
                        if is_header {
                            // The annotations so far belong to the script too.
                            script_annotations.extend(self.take_script_annotations());
                            script_annotations.push(annotation);
                        } else {
                            self.report_not_in_header(annotation);
                        }
                        continue;
                    }
                    let is_allowed_in_header =
                        targets.has_any(Targets::CLASS) || is_warning_region(self.name(annotation));
                    is_header &= is_allowed_in_header;
                    if !is_header {
                        after_header.push((annotation, targets));
                    }
                    if !targets.has_any(Targets::STANDALONE) {
                        self.pending.push((annotation, targets));
                    }
                }
                Stmt::Extends(_) | Stmt::ClassName(_) => {
                    let annotations = self.take_script_annotations();
                    if is_header {
                        script_annotations.extend(annotations);
                    }
                    for (annotation, targets) in after_header.drain(..) {
                        if targets.has_any(Targets::SCRIPT) {
                            self.report_not_in_header(annotation);
                        } else {
                            self.report_misplaced(
                                annotation,
                                "has to come after \"extends\" and \"class_name\"",
                            );
                        }
                    }
                    is_header = false;
                }
                Stmt::Expr(_) => {}
                _ => {
                    is_header = false;
                    after_header.clear();
                    self.check_member(statement);
                }
            }
        }
        if is_header {
            script_annotations.extend(self.take_script_annotations());
        }
        self.report_duplicates(&script_annotations);
        self.report_unused();
    }

    fn take_script_annotations(&mut self) -> Vec<&'a StmtAnnotation> {
        std::mem::take(&mut self.pending)
            .into_iter()
            .filter(|(_, targets)| targets.has_any(Targets::SCRIPT))
            .map(|(annotation, _)| annotation)
            .collect()
    }

    fn report_not_in_header(&mut self, annotation: &'a StmtAnnotation) {
        self.report_misplaced(
            annotation,
            "has to come before \"extends\" and \"class_name\"",
        );
    }

    fn check_inner_class(&mut self, body: &'a [Stmt]) {
        for statement in body {
            let Stmt::Annotation(annotation) = statement else {
                self.check_member(statement);
                continue;
            };
            let Some(targets) = self.targets(annotation) else {
                continue;
            };
            if targets == Targets::SCRIPT {
                self.report_misplaced(annotation, "can't be in an inner class");
            } else if !targets.has_any(Targets::STANDALONE) {
                self.pending.push((annotation, targets));
            }
        }
    }

    fn check_member(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Var(node) if node.is_static => {
                // `@warning_ignore` is the only one for static variables.
                self.apply_pending(Targets::STATEMENT, "a static variable");
            }
            Stmt::Var(_) => self.apply_pending(Targets::VARIABLE, "a variable"),
            Stmt::Const(_) => self.apply_pending(Targets::CONSTANT, "a constant"),
            Stmt::Signal(_) => self.apply_pending(Targets::SIGNAL, "a signal"),
            Stmt::Function(node) => {
                if node.is_static
                    && let Some(index) = self
                        .pending
                        .iter()
                        .position(|(_, targets)| targets.has_any(Targets::SCRIPT))
                {
                    let (annotation, _) = self.pending.remove(index);
                    self.report_misplaced(annotation, "can't be applied to a static function");
                }
                self.apply_pending(Targets::FUNCTION, "a function");
            }
            Stmt::Enum(_) => self.apply_pending(Targets::NONE, "an enum"),
            Stmt::Extends(_) => self.apply_pending(Targets::NONE, "\"extends\""),
            Stmt::Class(node) => {
                self.apply_pending(Targets::CLASS, "a class");
                self.check_inner_class(&node.body.body);
                return;
            }
            _ => {}
        }
        walk_statement(self, statement);
    }
}

/// Visits the statements in functions. Class members go through
/// [`AnnotationVisitor::check_member`].
impl<'a> Visitor<'a> for AnnotationVisitor<'a> {
    fn visit_statement(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Annotation(annotation) => {
                let Some(targets) = self.targets(annotation) else {
                    return;
                };
                if targets.has_any(Targets::STATEMENT) {
                    self.pending.push((annotation, targets));
                } else if !is_warning_region(self.name(annotation)) {
                    self.report_misplaced(annotation, "can't be in a function");
                }
                return;
            }
            Stmt::Match(node) => {
                self.pending.clear();
                let mut waits_for_branch = Vec::new();
                for item in &node.body {
                    match item {
                        MatchItem::Annotation(annotation) => {
                            let Some(targets) = self.targets(annotation) else {
                                continue;
                            };
                            if targets.has_any(Targets::STATEMENT) {
                                waits_for_branch.push((annotation, targets));
                            } else {
                                self.report_misplaced(
                                    annotation,
                                    "can't be between the branches of a \"match\"",
                                );
                            }
                        }
                        MatchItem::Branch(_) => waits_for_branch.clear(),
                        MatchItem::Pass(_) => {}
                    }
                }
                self.pending = waits_for_branch;
                self.report_unused();
            }
            _ => self.pending.clear(),
        }
        walk_statement(self, statement);
    }
}
