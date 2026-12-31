use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::Gitignore;
use nagg_ast::visitor::{Visitor, walk_expression, walk_module};
use nagg_ast::{Expr, ExprString, Module};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn missing_preload(checker: &mut Checker, module: &Module) {
    if !checker.is_enabled(Rule::MissingPreload)
        || memchr::memmem::find(checker.source.as_bytes(), b"preload").is_none()
    {
        return;
    }
    let Some(script) = checker.path.and_then(|path| std::path::absolute(path).ok()) else {
        return;
    };
    let mut preloads = Preloads {
        source: checker.source,
        paths: Vec::new(),
    };
    walk_module(&mut preloads, module);
    let Some(directory) = script.parent() else {
        return;
    };
    let project = directory
        .ancestors()
        .find(|directory| directory.join("project.godot").is_file());
    for path in preloads.paths {
        let content = path.content(checker.source);
        let file = if let Some(path) = content.strip_prefix("res://") {
            let Some(project) = project else {
                continue;
            };
            project.join(path)
        } else if content.contains("://") || content.contains('\\') {
            continue;
        } else {
            directory.join(content)
        };
        if !file.exists() && !is_ignored(&file) {
            checker.report(
                Rule::MissingPreload,
                format!("`{content}` doesn't exist"),
                path.range,
            );
        }
    }
}

struct Preloads<'a> {
    source: &'a str,
    paths: Vec<ExprString>,
}

impl<'a> Visitor<'a> for Preloads<'_> {
    fn visit_expression(&mut self, expression: &'a Expr) {
        if let Expr::Call(call) = expression
            && let Expr::Name(callee) = &call.callee
            && callee.text(self.source) == "preload"
            && let [argument] = call.arguments.arguments.as_slice()
            && let Expr::String(path) = argument.without_parentheses()
        {
            self.paths.push(*path);
        }
        walk_expression(self, expression);
    }
}

/// Ignored files may be generated or downloaded after checkout.
fn is_ignored(file: &Path) -> bool {
    for directory in file.ancestors().skip(1) {
        let gitignore: PathBuf = directory.join(".gitignore");
        if gitignore.is_file() {
            let (rules, _) = Gitignore::new(&gitignore);
            match rules.matched_path_or_any_parents(file, false) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        if directory.join(".git").exists() {
            break;
        }
    }
    false
}
