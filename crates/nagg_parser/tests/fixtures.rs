//! Parses the scripts in `tests/fixtures`, which Godot either accepts or
//! rejects.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use nagg_parser::parse;
use nagg_source_file::{LineColumn, LineIndex, SourceFile};

fn fixtures(directory: &str) -> Vec<(PathBuf, SourceFile)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join(directory))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "gd"))
        .collect();
    paths.sort();
    assert_ne!(paths.len(), 0, "no scripts in {directory}");
    paths
        .into_iter()
        .map(|path| {
            let source = SourceFile::from_bytes(std::fs::read(&path).unwrap()).unwrap();
            (PathBuf::from(path.file_name().unwrap()), source)
        })
        .collect()
}

fn render_errors(directory: &str) -> String {
    let mut output = String::new();
    for (path, source) in fixtures(directory) {
        let Err(errors) = parse(source.text()) else {
            writeln!(output, "{}: no errors", path.display()).unwrap();
            continue;
        };
        let line_index = LineIndex::from_source_text(source.text());
        for error in errors {
            let LineColumn { line, column } =
                line_index.line_column(error.range.start(), source.text());
            writeln!(
                output,
                "{}:{line}:{column}: {error} ({})",
                path.display(),
                error.name()
            )
            .unwrap();
        }
    }
    output
}

#[test]
fn valid_scripts_parse() {
    for directory in ["valid", "gdtoolkit/valid"] {
        for (path, source) in fixtures(directory) {
            if let Err(errors) = parse(source.text()) {
                panic!("{directory}/{}: {errors:?}", path.display());
            }
        }
    }
}

#[test]
fn invalid_scripts_are_rejected() {
    insta::assert_snapshot!(render_errors("invalid"));
}

#[test]
fn invalid_gdtoolkit_scripts_are_rejected() {
    insta::assert_snapshot!(render_errors("gdtoolkit/invalid"));
}
