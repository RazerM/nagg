use nagg_ast::{Expr, ExprUnary, OperatorKind, Precedence, Ranged, TextRange, TokenKind};

use crate::checker::Checker;
use crate::{Edit, Fix, Rule};

/// `negated-in`, `negated-is` and `negated-equality`.
pub(crate) fn negated_test(checker: &mut Checker, unary: &ExprUnary) {
    if !is_not(unary) {
        return;
    }
    let test = unary.operand.without_parentheses();
    let (rule, message, edit) = match test {
        Expr::Binary(binary) => {
            let [(operator, _)] = binary.rest.as_slice() else {
                return;
            };
            let replace = |content| Edit {
                range: operator.range,
                content,
            };
            match operator.kind {
                OperatorKind::Token(TokenKind::In) => (
                    Rule::NegatedIn,
                    "Use `not in` instead of negating `in`",
                    replace("not in"),
                ),
                OperatorKind::Token(TokenKind::EqualEqual) => (
                    Rule::NegatedEquality,
                    "Use `!=` instead of negating `==`",
                    replace("!="),
                ),
                OperatorKind::Token(TokenKind::BangEqual) => (
                    Rule::NegatedEquality,
                    "Use `==` instead of negating `!=`",
                    replace("=="),
                ),
                _ => return,
            }
        }
        Expr::TypeTest(type_test) => {
            let [type_test] = type_test.tests.as_slice() else {
                return;
            };
            if type_test.is_negated {
                return;
            }
            (
                Rule::NegatedIs,
                "Use `is not` instead of negating `is`",
                Edit::insert(type_test.type_hint.range.start(), "not "),
            )
        }
        _ => return,
    };
    if checker.is_enabled(rule) {
        let fix = remove_not(checker, unary, test.range(), edit);
        checker.report_with_fix(rule, message, unary.range, fix);
    }
}

pub(crate) fn is_not(unary: &ExprUnary) -> bool {
    matches!(
        unary.operator.kind,
        OperatorKind::Token(TokenKind::Not | TokenKind::Bang)
    )
}

/// Records where removing `not` could change the order of operations.
pub(crate) fn find_tight_operands(checker: &mut Checker, expression: &Expr) {
    match expression {
        Expr::Binary(binary) if binary.precedence > Precedence::LogicNot => {
            for (_, operand) in &binary.rest {
                checker.tight_operands.push(operand.start());
            }
        }
        Expr::Unary(unary) if !is_not(unary) => {
            checker.tight_operands.push(unary.operand.start());
        }
        Expr::Await(node) => checker.tight_operands.push(node.value.start()),
        _ => {}
    }
}

fn remove_not(checker: &Checker, unary: &ExprUnary, test: TextRange, edit: Edit) -> Option<Fix> {
    // `a == not b in c` would become `(a == b) not in c`.
    if checker.tight_operands.contains(&unary.range.start()) {
        return None;
    }
    let source = checker.source;
    let before = TextRange::new(unary.range.start(), test.start());
    let after = TextRange::new(test.end(), unary.range.end());
    let has_line_break = |range: TextRange| source[range].contains('\n');
    if has_line_break(before) || has_line_break(after) {
        return None;
    }
    // Keep neighbouring words separate when rewriting `and!(a in b)and`.
    let is_word = |character: char| character.is_alphanumeric() || character == '_';
    let follows_word = source[..usize::from(before.start())].ends_with(is_word);
    let precedes_word = source[usize::from(after.end())..].starts_with(is_word);
    let space = |is_needed| if is_needed { " " } else { "" };
    // A multiline test may need parentheses for line continuation.
    let keeps_parentheses = has_line_break(test) && !after.is_empty();
    let removed = if keeps_parentheses {
        TextRange::new(before.start(), unary.operand.start())
    } else {
        before
    };
    let mut edits = vec![
        Edit {
            range: removed,
            content: space(follows_word),
        },
        edit,
    ];
    if !keeps_parentheses && !after.is_empty() {
        edits.push(Edit {
            range: after,
            content: space(precedes_word),
        });
    }
    Some(Fix::safe(edits))
}
