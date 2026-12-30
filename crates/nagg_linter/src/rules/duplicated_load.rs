use std::collections::HashSet;

use nagg_ast::visitor::{Visitor, walk_expression, walk_module};
use nagg_ast::{Expr, ExprString, Module, StringKind};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn duplicated_load(checker: &mut Checker, module: &Module) {
    if !checker.is_enabled(Rule::DuplicatedLoad)
        || memchr::memmem::find(checker.source.as_bytes(), b"load").is_none()
    {
        return;
    }
    let mut loads = Loads {
        source: checker.source,
        paths: Vec::new(),
    };
    walk_module(&mut loads, module);
    let mut paths = loads.paths;
    // The callee and its arguments are visited before what follows them, so
    // only calls inside arguments can be out of order.
    paths.sort_by_key(|path| path.range.start());

    let mut seen = HashSet::new();
    for path in paths {
        let text = &checker.source[path.range];
        let content = path.content(checker.source);
        // A backslash doesn't start an escape in a raw string.
        let is_raw = path.kind == StringKind::Raw && content.contains('\\');
        if !seen.insert((content, is_raw)) {
            checker.report(
                Rule::DuplicatedLoad,
                format!("Duplicate load of `{text}`"),
                path.range,
            );
        }
    }
}

struct Loads<'a> {
    source: &'a str,
    paths: Vec<ExprString>,
}

impl<'a> Visitor<'a> for Loads<'_> {
    fn visit_expression(&mut self, expression: &'a Expr) {
        if let Expr::Call(call) = expression
            && let Expr::Name(callee) = &call.callee
            && matches!(callee.text(self.source), "load" | "preload")
            && let Some(argument) = call.arguments.arguments.first()
            && let Expr::String(path) = argument.without_parentheses()
        {
            self.paths.push(*path);
        }
        walk_expression(self, expression);
    }
}
