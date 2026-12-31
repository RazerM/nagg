use std::hint::black_box;
use std::path::Path;

use divan::Bencher;
use nagg_formatter::{FormatOptions, format_parsed};
use nagg_linter::{RuleSet, Settings, lint_parsed};
use nagg_parser::{parse, tokens};
use nagg_source_file::{LineIndex, SourceFile};

const FILES: &[&str] = &[
    "Pixelorama/src/UI/Canvas/Indicators.gd",
    "godot-demo-projects/2d/dodge_the_creeps/main.gd",
    "material-maker/material_maker/main_window.gd",
];

fn main() {
    divan::main();
}

fn read(path: &str) -> SourceFile {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/benchmarks/corpus");
    let bytes = std::fs::read(corpus.join(path)).expect("run python3 scripts/benchmarks/setup.py");
    SourceFile::from_bytes(bytes).unwrap()
}

#[divan::bench(args = FILES)]
fn lexer(bencher: Bencher, path: &str) {
    let source = read(path);
    bencher.bench_local(|| {
        for token in tokens(black_box(source.text())) {
            black_box(token);
        }
    });
}

#[divan::bench(args = FILES)]
fn parser(bencher: Bencher, path: &str) {
    let source = read(path);
    bencher.bench_local(|| parse(black_box(source.text())).unwrap());
}

#[divan::bench(args = FILES)]
fn linter(bencher: Bencher, path: &str) {
    let source = read(path);
    let parsed = parse(source.text()).unwrap();
    let index = LineIndex::from_source_text(source.text());
    let settings = Settings {
        rules: RuleSet::all(),
        ..Settings::default()
    };
    bencher.bench_local(|| lint_parsed(source.text(), None, black_box(&parsed), &index, &settings));
}

#[divan::bench(args = FILES)]
fn formatter(bencher: Bencher, path: &str) {
    let source = read(path);
    let parsed = parse(source.text()).unwrap();
    let options = FormatOptions::default();
    bencher.bench_local(|| format_parsed(source.text(), black_box(&parsed), &options));
}
