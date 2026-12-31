use nagg_ast::{Expr, ExprCall, Ranged, StringKind, TextRange, TextSize};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

pub(crate) fn signal_as_string(checker: &mut Checker, call: &ExprCall) {
    let source = checker.source;
    let function = match &call.callee {
        Expr::Name(name) => *name,
        Expr::Attribute(attribute) => attribute.attribute,
        _ => return,
    };
    let (signal_function, argument_count) = match function.text(source) {
        "emit_signal" => ("emit", 1),
        "connect" => ("connect", 2),
        "disconnect" => ("disconnect", 2),
        "is_connected" => ("is_connected", 2),
        _ => return,
    };
    let arguments = &call.arguments;
    let Some(Expr::String(string)) = arguments.arguments.first() else {
        return;
    };
    let signal = string.content(source);
    if !matches!(string.kind, StringKind::Regular | StringKind::StringName)
        || arguments.arguments.len() < argument_count
        || !is_name(signal)
        || !checker.is_enabled(Rule::SignalAsString)
    {
        return;
    }
    let next = arguments
        .arguments
        .get(1)
        .map_or_else(|| arguments.range.end() - TextSize::of(")"), Ranged::start);
    let replaced = TextRange::new(function.range.start(), next);
    // A local variable can hide the signal in an unqualified call.
    let is_ambiguous = matches!(call.callee, Expr::Name(_))
        && checker
            .function
            .is_some_and(|function| checker.names.count(function, signal) > 0);
    let has_line_break = source[replaced].contains(['#', '\n']);
    let fix = (!is_ambiguous && !has_line_break).then(|| {
        let content = format!("{signal}.{signal_function}(");
        Fix::unsafe_to_apply(vec![Edit::replace(replaced, content)])
    });
    checker.report_with_fix(
        Rule::SignalAsString,
        format!("Call `{signal}.{signal_function}()` directly"),
        string.range,
        fix,
    );
}

fn is_name(text: &str) -> bool {
    !text.starts_with(|first: char| first.is_ascii_digit())
        && !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_alphanumeric() || character == '_')
}
