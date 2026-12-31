use nagg_ast::{Expr, IfBranch, OperatorKind, Precedence, Ranged, Stmt, TextRange, TokenKind};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

pub(crate) fn needless_bool(checker: &mut Checker, body: &[Stmt]) {
    if !checker.is_enabled(Rule::NeedlessBool) {
        return;
    }
    for (index, statement) in body.iter().enumerate() {
        let Stmt::If(node) = statement else {
            continue;
        };
        let (branch, other) = match node.branches.as_slice() {
            [branch] => (branch, body.get(index + 1)),
            [branch, last] if last.test.is_none() => (branch, only_statement(last)),
            _ => continue,
        };
        let source = checker.source;
        let returned = |statement: Option<&Stmt>| returned_bool(statement?, source);
        let (Some(value), Some(other_value), Some(other), Some(test)) = (
            returned(only_statement(branch)),
            returned(other),
            other,
            &branch.test,
        ) else {
            continue;
        };
        if value == other_value || !is_bool(test, source) {
            continue;
        }
        let range = TextRange::new(statement.start(), other.end());
        let fix = return_test(checker, range, test, value);
        checker.report_with_fix(
            Rule::NeedlessBool,
            "Return a boolean expression directly",
            range,
            fix,
        );
    }
}

fn only_statement(branch: &IfBranch) -> Option<&Stmt> {
    match branch.body.body.as_slice() {
        [statement] => Some(statement),
        _ => None,
    }
}

fn returned_bool(statement: &Stmt, source: &str) -> Option<bool> {
    let Stmt::Return(node) = statement else {
        return None;
    };
    bool_literal(node.value.as_ref()?, source)
}

fn bool_literal(expression: &Expr, source: &str) -> Option<bool> {
    match &source[expression.without_parentheses().range()] {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Only return the condition directly if we know it evaluates to a `bool`.
fn is_bool(expression: &Expr, source: &str) -> bool {
    match expression.without_parentheses() {
        Expr::Unary(unary) => matches!(
            unary.operator.kind,
            OperatorKind::Token(TokenKind::Not | TokenKind::Bang)
        ),
        Expr::Binary(binary) => matches!(
            binary.precedence,
            Precedence::LogicOr
                | Precedence::LogicAnd
                | Precedence::ContentTest
                | Precedence::Comparison
        ),
        Expr::TypeTest(_) => true,
        expression => bool_literal(expression, source).is_some(),
    }
}

fn return_test(checker: &Checker, range: TextRange, test: &Expr, value: bool) -> Option<Fix> {
    let before = TextRange::new(range.start(), test.start());
    let after = TextRange::new(test.end(), range.end());
    let has_comment = |range: TextRange| checker.source[range].contains('#');
    if has_comment(before) || has_comment(after) || !checker.starts_line(range.start()) {
        return None;
    }
    let content = if value {
        "return "
    } else {
        // Only add `not` if it applies to the whole test without extra parentheses.
        let is_single_test = match test {
            Expr::Paren(_) | Expr::TypeTest(_) => true,
            Expr::Binary(binary) => binary.precedence > Precedence::LogicNot,
            _ => false,
        };
        if !is_single_test {
            return None;
        }
        "return not "
    };
    Some(Fix {
        edits: vec![
            Edit {
                range: before,
                content,
            },
            Edit::delete(after),
        ],
    })
}
