//! Lints the scripts in `tests/fixtures` with all rules.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use nagg_linter::{Applicability, Rule, RuleSet, Settings, add_ignores, lint, lint_and_fix};
use nagg_source_file::{LineIndex, SourceFile};

fn render_problems(directory: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join(directory))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();

    let mut output = String::new();
    for path in paths {
        let name = path.file_name().unwrap().to_str().unwrap();
        let mut settings = Settings {
            rules: RuleSet::all(),
            ..Settings::default()
        };
        // Other fixtures use `print` as a placeholder statement.
        if name != "print_call.gd" {
            settings.rules.remove(Rule::PrintCall);
        }
        let source = SourceFile::from_bytes(std::fs::read(&path).unwrap()).unwrap();
        let line_index = LineIndex::from_source_text(source.text());
        let diagnostics = lint(source.text(), None, &line_index, &settings);
        if diagnostics.is_empty() {
            writeln!(output, "{name}: no problems").unwrap();
        }
        for diagnostic in diagnostics {
            let start = line_index.line_column(diagnostic.range.start(), source.text());
            let end = line_index.line_column(diagnostic.range.end(), source.text());
            assert_eq!(start.line, diagnostic.line);
            writeln!(
                output,
                "{name}:{}:{}-{}:{}: {} ({})",
                start.line,
                start.column,
                end.line,
                end.column,
                diagnostic.message,
                diagnostic.kind.name()
            )
            .unwrap();
        }
    }
    output
}

#[test]
fn problems() {
    insta::assert_snapshot!(render_problems("lint"));
}

#[test]
fn gdtoolkit_problems() {
    insta::assert_snapshot!(render_problems("gdtoolkit/lint"));
}

#[test]
fn invalid_scripts_only_report_parse_errors() {
    insta::assert_snapshot!(render_problems("invalid"));
}

#[test]
fn fixes() {
    let settings = Settings {
        rules: RuleSet::all(),
        ..Settings::default()
    };
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fix");
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let file_name = path.file_name().unwrap().to_str().unwrap();
        let Some(name) = file_name.strip_suffix(".in.gd") else {
            continue;
        };
        let input = std::fs::read_to_string(&path).unwrap();
        let expected =
            std::fs::read_to_string(path.with_file_name(format!("{name}.out.gd"))).unwrap();

        let fix = |script| lint_and_fix(script, None, &settings, Applicability::Unsafe);
        assert_eq!(fix(&input).text, expected, "{name}");
        assert_eq!(fix(&expected).fixed_count, 0, "{name}");
    }
}

#[test]
fn ignores() {
    let settings = Settings {
        rules: RuleSet::all(),
        ..Settings::default()
    };
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ignore");
    let input = std::fs::read_to_string(directory.join("ignores.in.gd")).unwrap();
    let expected = std::fs::read_to_string(directory.join("ignores.out.gd")).unwrap();

    let result = add_ignores(&input, None, &settings);

    assert_eq!(result.text, expected);
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(add_ignores(&expected, None, &settings).text, expected);
}

#[test]
fn every_problem_can_be_ignored() {
    let settings = Settings {
        rules: RuleSet::all(),
        ..Settings::default()
    };
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/lint");
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let input = SourceFile::from_bytes(std::fs::read(&path).unwrap()).unwrap();

        let result = add_ignores(input.text(), None, &settings);

        let remaining: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|diagnostic| !diagnostic.kind.name().ends_with("suppression-comment"))
            .collect();
        assert!(remaining.is_empty(), "{}: {remaining:#?}", path.display());
    }
}
