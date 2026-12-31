//! One module for each rule, or for rules that share their implementation. The
//! rules are documented in `docs/rules`.

pub(crate) mod annotations;
pub(crate) mod assert_with_effect;
pub(crate) mod class_definitions_order;
pub(crate) mod comparison_with_itself;
pub(crate) mod duplicated_load;
pub(crate) mod duplicated_name;
pub(crate) mod expression_not_assigned;
pub(crate) mod function_arguments_number;
pub(crate) mod inconsistent_indentation;
pub(crate) mod loop_mutation;
pub(crate) mod max_file_lines;
pub(crate) mod max_line_length;
pub(crate) mod max_public_methods;
pub(crate) mod max_returns;
pub(crate) mod misplaced_extends;
pub(crate) mod missing_preload;
pub(crate) mod mixed_tabs_and_spaces;
pub(crate) mod names;
pub(crate) mod names_in_scope;
pub(crate) mod needless_bool;
pub(crate) mod negated_test;
pub(crate) mod no_elif_return;
pub(crate) mod no_else_return;
pub(crate) mod not_in_loop;
pub(crate) mod print_call;
pub(crate) mod returns;
pub(crate) mod shadowed_class;
pub(crate) mod signal_as_string;
pub(crate) mod trailing_whitespace;
pub(crate) mod unchecked_open;
pub(crate) mod unnecessary_keys;
pub(crate) mod unnecessary_pass;
pub(crate) mod unreachable_code;
pub(crate) mod unused_argument;
pub(crate) mod unused_variable;

use nagg_parser::Parsed;

use crate::checker::Checker;

/// Runs the rules that check the text instead of the syntax tree.
pub(crate) fn check_lines(checker: &mut Checker, parsed: &Parsed) {
    max_file_lines::max_file_lines(checker);
    max_line_length::max_line_length(checker);
    trailing_whitespace::trailing_whitespace(checker);
    mixed_tabs_and_spaces::mixed_tabs_and_spaces(checker);
    inconsistent_indentation::inconsistent_indentation(checker, &parsed.inconsistent_indentation);
}
