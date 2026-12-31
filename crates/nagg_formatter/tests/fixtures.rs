use std::path::{Path, PathBuf};

use nagg_formatter::{FormatError, FormatOptions, Indent, format, format_safely};

/// Pairs from gdtoolkit that are formatted differently on purpose.
///
/// - `blockless_class`: only the first member on the line of `class` is in the
///   class, like in Godot.
/// - `bug_136_empty_comma_separated_list`: comments in empty lists are
///   indented.
/// - `bug_326_multistatement_lambda_corner_case` and
///   `bug_339_multiline_lambda`: a comma ends a multiline lambda if the bracket
///   after it can't. gdtoolkit's output isn't valid in Godot.
/// - `multiline_annotations_w_comments`: comments stay on the line of the
///   bracket they follow, like in calls.
/// - `multiline_match_statements`: calls in patterns are split if they are too
///   long.
/// - `rstrings`: backslashes in raw strings are kept, because they are part of
///   the value.
///
/// Other differences include omitting the space after a leading dot, starting
/// dictionary values on the same line as their keys and breaking long calls
/// inside the argument list.
const INTENTIONAL_DIFFERENCES: [&str; 25] = [
    "array_n_dict_expression_comments",
    "attribute_expressions",
    "blockless_class",
    "bug_136_empty_comma_separated_list",
    "bug_156_trailing_comma_corner_case",
    "bug_160_multiline_call_chaining",
    "bug_195_dot_chain_corner_case",
    "bug_326_multistatement_lambda_corner_case",
    "bug_334_multiline_lambda",
    "bug_339_multiline_lambda",
    "bug_417_docstrings_duplicated_into_lambda",
    "bug_432_comment_duplicated_into_nested_collection",
    "call_expressions",
    "complex_dot_chains",
    "complex_multistatement_lambdas",
    "complex_trailing_comma_scenarios",
    "force_multiline_dict",
    "if_corner_case",
    "long_attribute_expression_corner_case",
    "long_dict_expressions",
    "multiline_annotations_w_comments",
    "multiline_match_statements",
    "parentheses_expressions_removal",
    "rstrings",
    "test_corner_cases",
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

/// The inputs in `directory` with their expected outputs, by name.
fn pairs(directory: &str) -> Vec<(String, String, String)> {
    let mut pairs: Vec<_> = std::fs::read_dir(fixtures().join(directory))
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name()?.to_str()?.strip_suffix(".in.gd")?;
            let input = std::fs::read_to_string(&path).unwrap();
            let expected =
                std::fs::read_to_string(path.with_file_name(format!("{name}.out.gd"))).unwrap();
            Some((name.to_string(), input, expected))
        })
        .collect();
    pairs.sort();
    pairs
}

#[test]
fn pairs_match() {
    let options = FormatOptions::default();
    for (name, input, expected) in pairs("format") {
        assert_eq!(format_safely(&input, &options).unwrap(), expected, "{name}");
        assert_eq!(format(&expected, &options).unwrap(), expected, "{name}");
    }
}

#[test]
fn gdtoolkit_pairs_match() {
    let options = FormatOptions::default();
    for (name, input, expected) in pairs("gdtoolkit/format") {
        if INTENTIONAL_DIFFERENCES.contains(&name.as_str()) {
            continue;
        }
        assert_eq!(format_safely(&input, &options).unwrap(), expected, "{name}");
        assert_eq!(format(&expected, &options).unwrap(), expected, "{name}");
    }
}

#[test]
fn intentional_differences_from_gdtoolkit() {
    let options = FormatOptions::default();
    for (name, input, expected) in pairs("gdtoolkit/format") {
        if INTENTIONAL_DIFFERENCES.contains(&name.as_str()) {
            let formatted = format_safely(&input, &options).unwrap();
            assert_ne!(formatted, expected, "{name}");
            insta::assert_snapshot!(name, formatted);
        }
    }
}

#[test]
fn pairs_are_safe_at_other_widths() {
    for directory in ["format", "gdtoolkit/format"] {
        for (name, input, _) in pairs(directory) {
            for line_length in [1, 30, 60] {
                let options = FormatOptions {
                    line_length,
                    indent: Indent::Spaces(4),
                };
                if let Err(error) = format_safely(&input, &options) {
                    panic!("{name} at {line_length}: {error:?}");
                }
            }
        }
    }
}

/// gdtoolkit turns the valid script into the invalid one.
#[test]
fn lambda_in_array_stays_valid() {
    let options = FormatOptions {
        indent: Indent::Spaces(4),
        ..FormatOptions::default()
    };
    let valid = std::fs::read_to_string(fixtures().join("valid/lambda_in_array.gd")).unwrap();
    let invalid = std::fs::read_to_string(fixtures().join("invalid/lambda_in_array.gd")).unwrap();

    insta::assert_snapshot!(format_safely(&valid, &options).unwrap());
    assert!(matches!(
        format_safely(&invalid, &options),
        Err(FormatError::Parse(_))
    ));
}

/// Godot checks the indentation of the line after a lambda, even in brackets.
#[test]
fn excluded_code_with_mixed_indentation_is_rejected() {
    let source =
        "func f(list):\n    # nagg: ignore[format]\n    list.map(func(x): return x\n      )\n";

    assert!(matches!(
        format_safely(source, &FormatOptions::default()),
        Err(FormatError::MixedIndentation)
    ));
}

/// Every nested call has two possible layouts.
#[test]
fn nested_chains_take_polynomial_time() {
    let mut source = String::from("some_value");
    for _ in 0..60 {
        source = format!("object.method({source}, argument)");
    }

    format_safely(&format!("var x = {source}\n"), &FormatOptions::default()).unwrap();
}
