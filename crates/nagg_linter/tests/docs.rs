//! Checks the documentation of the rules in `docs` against the linter.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use nagg_linter::settings::NamePatterns;
use nagg_linter::{Applicability, Category, Rule, RuleSet, Settings, lint, lint_and_fix};
use nagg_source_file::LineIndex;

fn docs_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn read_page(rule: Rule) -> String {
    let path = docs_directory().join(format!("rules/{}.md", rule.name()));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n")
}

/// The scripts in a page: the example, and what to use instead.
fn examples(page: &str) -> Vec<&str> {
    page.split("```gdscript\n")
        .skip(1)
        .map(|rest| rest.split_once("```").unwrap().0)
        .collect()
}

fn all_rules() -> Settings {
    Settings {
        rules: RuleSet::all(),
        ..Settings::default()
    }
}

fn problems(source: &str, path: Option<&Path>) -> Vec<&'static str> {
    let line_index = LineIndex::from_source_text(source);
    lint(source, path, &line_index, &all_rules())
        .iter()
        .map(|diagnostic| diagnostic.kind.name())
        .collect()
}

#[test]
fn every_rule_has_a_page() {
    let pages: BTreeSet<String> = std::fs::read_dir(docs_directory().join("rules"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    let expected: BTreeSet<String> = Rule::ALL
        .iter()
        .map(|rule| format!("{}.md", rule.name()))
        .collect();
    assert_eq!(pages, expected);

    for rule in Rule::ALL {
        let title = format!("# {}\n", rule.name());
        assert!(read_page(*rule).starts_with(&title), "{}", rule.name());
    }
}

#[test]
fn list_has_every_rule() {
    let list = std::fs::read_to_string(docs_directory().join("rules.md")).unwrap();
    for rule in Rule::ALL {
        let name = rule.name();
        let link = format!("| [`{name}`](rules/{name}.md) ");
        let rows: Vec<&str> = list
            .lines()
            .filter(|line| line.starts_with(&link))
            .collect();
        let [row] = rows[..] else {
            panic!("{name} is in the list {} times", rows.len());
        };
        let has_fix = read_page(*rule).contains("\n## Fix\n");
        assert_eq!(row.contains("🛠️"), has_fix, "{name}");
    }
}

#[test]
fn list_has_the_categories() {
    let list = std::fs::read_to_string(docs_directory().join("rules.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let sections: Vec<&str> = list.split("\n## ").skip(1).collect();
    assert_eq!(sections.len(), Category::ALL.len());
    for (section, category) in sections.into_iter().zip(Category::ALL) {
        let name = section.lines().next().unwrap().to_lowercase();
        assert_eq!(name, category.name());
        let is_on = section.contains("\nOn by default.");
        assert_eq!(is_on, category.is_on_by_default(), "{name}");
        assert_eq!(section.contains("\nOff by default."), !is_on, "{name}");
        for rule in Rule::ALL {
            let has_rule = section.contains(&format!("| [`{}`]", rule.name()));
            assert_eq!(has_rule, rule.category() == *category, "{}", rule.name());
        }
    }
}

#[test]
fn examples_have_the_problem() {
    for rule in Rule::ALL {
        let page = read_page(*rule);
        let (example, instead) = match examples(&page)[..] {
            [] => continue,
            [example, instead] => (example, instead),
            _ => panic!("{} needs two examples", rule.name()),
        };
        // Only the `missing-preload` examples refer to files in the test project.
        let script = docs_directory().join("../tests/fixtures/project/script.gd");
        let path = (*rule == Rule::MissingPreload).then_some(script.as_path());
        let found = problems(example, path);
        assert!(found.contains(&rule.name()), "{}: {found:?}", rule.name());
        assert_eq!(problems(instead, path), [""; 0], "{}", rule.name());

        let fixed = lint_and_fix(example, path, &all_rules(), Applicability::Unsafe);
        if page.contains("\n## Fix\n") {
            assert_eq!(fixed.text, instead, "{}", rule.name());
        } else {
            assert_eq!(fixed.fixed_count, 0, "{}", rule.name());
        }
    }
}

#[test]
fn configuration_has_the_default_patterns() {
    let configuration = std::fs::read_to_string(docs_directory().join("configuration.md"))
        .unwrap()
        .replace("\r\n", "\n");
    for rule in Rule::ALL {
        let Some(pattern) = NamePatterns::default_pattern(*rule) else {
            continue;
        };
        let option = format!("#### `{}`\n\n**Default**: `'{pattern}'`\n", rule.name());
        assert!(configuration.contains(&option), "{option}");
    }
}
