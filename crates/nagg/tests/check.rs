use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn check(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("check")
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

/// Windows has other path separators and error messages.
fn stderr(output: &Output) -> String {
    let output = std::str::from_utf8(&output.stderr).unwrap();
    if cfg!(windows) {
        output.replace('\\', "/").replace(
            "The system cannot find the file specified.",
            "No such file or directory",
        )
    } else {
        output.to_string()
    }
}

#[test]
fn valid_script() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "pass").unwrap();

    let output = check(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "Success: no problems found\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn problems_are_sorted_by_file_and_line() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("first.gd"),
        "var Second = 1\nconst third = 1\n",
    )
    .unwrap();
    fs::write(directory.path().join("second.gd"), "var Xx = 1").unwrap();

    let output = check(directory.path(), &["second.gd", "first.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @r#"
    second.gd:1: Error: Class-scope variable name "Xx" is not valid (class-variable-name)
    first.gd:1: Error: Class-scope variable name "Second" is not valid (class-variable-name)
    first.gd:2: Error: Definition out of order (class-definitions-order)
    first.gd:2: Error: Constant name "third" is not valid (constant-name)
    Failure: 4 problems found
    "#);
}

#[test]
fn parse_errors_show_the_line() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "func callbacks():\n\treturn [\n\t\tfunc():\n\t\t\tpass\n\t\t]\n",
    )
    .unwrap();

    let output = check(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @"
    script.gd:5: Error: Unindent to column 8 after a multiline lambda doesn't match an enclosing block, expected 0, 4 or 12 (invalid-dedent)
       |
     5 |         ]
       | ^^^^^^^^^
       = help: Godot ignores the indentation of brackets when a multiline lambda ends. Move the closing bracket to the end of the lambda's last line, or put a comma after the lambda's last statement
    Failure: 1 problem found
    ");
}

#[test]
fn missing_file() {
    let directory = TempDir::new().unwrap();

    let output = check(directory.path(), &["nonexistent.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @"
    Cannot open file 'nonexistent.gd': No such file or directory
    Failure: 1 problem found
    ");
}

#[test]
fn directories_are_searched_except_excluded_ones() {
    let directory = TempDir::new().unwrap();
    for name in [".git", "addons", "game/actors"] {
        fs::create_dir_all(directory.path().join(name)).unwrap();
        fs::write(directory.path().join(name).join("script.gd"), "var Xx = 1").unwrap();
    }
    fs::write(directory.path().join("game/notes.txt"), "var Xx = 1").unwrap();
    fs::write(
        directory.path().join("gdlintrc"),
        "excluded_directories: !!set\n  .git: null\n  addons: null\n",
    )
    .unwrap();

    let output = check(directory.path(), &[".", "addons/script.gd"]);

    insta::assert_snapshot!(stderr(&output), @r#"
    ./game/actors/script.gd:1: Error: Class-scope variable name "Xx" is not valid (class-variable-name)
    Failure: 1 problem found
    "#);
}

#[test]
fn config_of_a_parent_directory_is_used() {
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("game")).unwrap();
    fs::write(
        directory.path().join(".gdlintrc"),
        "disable:\n  - constant-name\nclass-variable-name: '[A-Z]'\nmax-file-lines: 2\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("game/script.gd"),
        "const lower = 1\nvar X = 1\nvar Xx = 1\n",
    )
    .unwrap();

    let output = check(&directory.path().join("game"), &["script.gd"]);

    insta::assert_snapshot!(stderr(&output), @r#"
    script.gd:3: Error: File has more than 2 lines (max-file-lines)
    script.gd:3: Error: Class-scope variable name "Xx" is not valid (class-variable-name)
    Failure: 2 problems found
    "#);
}

#[test]
fn invalid_config() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("gdlintrc"), "max-returns: many\n").unwrap();
    fs::write(directory.path().join("script.gd"), "pass").unwrap();

    let output = check(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .trim_end()
            .ends_with("gdlintrc': Option 'max-returns' has to be a whole number")
    );
}

#[test]
fn nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "line-length = 12\nexclude = [\"addons\"]\n\n[check]\ndisable = [\"constant-name\"]\nclass-variable-name = \"[A-Z]\"\n",
    )
    .unwrap();
    // Only used if there is no `nagg.toml`.
    fs::write(directory.path().join("gdlintrc"), "max-line-length: 5\n").unwrap();
    fs::create_dir(directory.path().join("addons")).unwrap();
    fs::write(directory.path().join("addons/script.gd"), "var Xx = 1").unwrap();
    fs::create_dir(directory.path().join("game")).unwrap();
    fs::write(
        directory.path().join("game/script.gd"),
        "const lower = 1\nvar X = 1\nvar Xx = 1\n",
    )
    .unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @r#"
    ./game/script.gd:1: Error: Line is longer than 12 characters (max-line-length)
    ./game/script.gd:3: Error: Class-scope variable name "Xx" is not valid (class-variable-name)
    Failure: 2 problems found
    "#);
}

#[test]
fn unknown_rule_in_nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[check]\ndisable = [\"constant-names\"]\n",
    )
    .unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .trim_end()
            .ends_with("nagg.toml': Unknown rule 'constant-names' in option 'disable'")
    );
}

#[test]
fn fix() {
    let directory = TempDir::new().unwrap();
    let fixable = directory.path().join("fixable.gd");
    fs::write(&fixable, "func jump():\r\n\tpass\r\n\tprint(1) \r\n").unwrap();
    let invalid = directory.path().join("invalid.gd");
    fs::write(&invalid, "var Value = 1 \nvar = 2\n").unwrap();
    let partly_fixable = directory.path().join("partly_fixable.gd");
    fs::write(&partly_fixable, "\n \nvar Value = 1\n").unwrap();
    let arguments = ["fixable.gd", "invalid.gd", "partly_fixable.gd"];

    let output = check(directory.path(), &arguments);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @r#"
    fixable.gd:2: Error: Unnecessary "pass" statement (unnecessary-pass)
    fixable.gd:3: Error: Trailing whitespace (trailing-whitespace)
    invalid.gd:2: Error: Expected a name after `var`, found `=` (syntax-error)
       |
     2 | var = 2
       |     ^
    partly_fixable.gd:2: Error: Trailing whitespace (trailing-whitespace)
    partly_fixable.gd:3: Error: Class-scope variable name "Value" is not valid (class-variable-name)
    Failure: 5 problems found
    3 problems can be fixed with --fix
    "#);

    let output = check(directory.path(), &[&["--fix"], &arguments[..]].concat());

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @r#"
    invalid.gd:2: Error: Expected a name after `var`, found `=` (syntax-error)
       |
     2 | var = 2
       |     ^
    partly_fixable.gd:3: Error: Class-scope variable name "Value" is not valid (class-variable-name)
    Fixed 3 problems
    Failure: 2 problems found
    "#);
    assert_eq!(
        fs::read_to_string(&fixable).unwrap(),
        "func jump():\r\n\tprint(1)\r\n"
    );
    assert_eq!(
        fs::read_to_string(&invalid).unwrap(),
        "var Value = 1 \nvar = 2\n"
    );
    assert_eq!(
        fs::read_to_string(&partly_fixable).unwrap(),
        "\n\nvar Value = 1\n"
    );

    let output = check(directory.path(), &["--fix", "fixable.gd"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "Success: no problems found\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn gitlab_report() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "\nvar Xx = 1\nclass Inner:\n\tvar Xx = 2\n",
    )
    .unwrap();

    let output = check(directory.path(), &["--output-format", "gitlab", "."]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "");
    insta::assert_snapshot!(stdout(&output), @r#"
    [
      {
        "description": "Class-scope variable name \"Xx\" is not valid",
        "check_name": "class-variable-name",
        "fingerprint": "8abf640bcd811cfb3b24c5087d6ad142",
        "severity": "major",
        "location": {
          "path": "script.gd",
          "lines": {
            "begin": 2
          }
        }
      },
      {
        "description": "Class-scope variable name \"Xx\" is not valid",
        "check_name": "class-variable-name",
        "fingerprint": "df7c0386aa25eacd74b36d471d7c1798",
        "severity": "major",
        "location": {
          "path": "script.gd",
          "lines": {
            "begin": 4
          }
        }
      }
    ]
    "#);
}

#[test]
fn gitlab_report_without_problems() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "pass").unwrap();

    let output = check(
        directory.path(),
        &["-v", "--output-format=gitlab", "script.gd"],
    );

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "[]\n");
}

#[test]
fn current_directory_is_the_default() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "var Xx = 1").unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @r#"
    ./script.gd:1: Error: Class-scope variable name "Xx" is not valid (class-variable-name)
    Failure: 1 problem found
    "#);
}

#[test]
fn usage_errors() {
    let directory = TempDir::new().unwrap();

    let output = check(directory.path(), &["--output-format", "xml"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
}
