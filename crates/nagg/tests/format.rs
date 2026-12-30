use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

fn format(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("format")
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap()
}

fn format_stdin(directory: &Path, arguments: &[&str], input: &str) -> Output {
    let mut process = Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("format")
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    process.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    with_unix_wording(&output.stdout)
}

fn stderr(output: &Output) -> String {
    with_unix_wording(&output.stderr)
}

/// Windows has other path separators and error messages.
fn with_unix_wording(output: &[u8]) -> String {
    let output = std::str::from_utf8(output).unwrap();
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
fn files_are_rewritten() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("first.gd"), "var x=1").unwrap();
    fs::write(directory.path().join("second.gd"), "var x = 1\n").unwrap();

    let output = format(directory.path(), &["first.gd", "second.gd"]);

    assert_eq!(output.status.code(), Some(0));
    insta::assert_snapshot!(stdout(&output), @"
    reformatted first.gd
    1 file reformatted, 1 file left unchanged.
    ");
    assert_eq!(stderr(&output), "");
    let first = fs::read_to_string(directory.path().join("first.gd")).unwrap();
    assert_eq!(first, "var x = 1\n");
}

#[test]
fn check_leaves_files_alone() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("first.gd"), "var x=1").unwrap();
    fs::write(directory.path().join("second.gd"), "var x = 1\n").unwrap();

    let output = format(directory.path(), &["--check", "first.gd", "second.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @"
    would reformat first.gd
    1 file would be reformatted, 1 file would be left unchanged.
    ");
    let first = fs::read_to_string(directory.path().join("first.gd")).unwrap();
    assert_eq!(first, "var x=1");
}

#[test]
fn check_succeeds_if_nothing_changes() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "var x = 1\n").unwrap();

    let output = format(directory.path(), &["--check", "script.gd"]);

    assert_eq!(output.status.code(), Some(0));
    insta::assert_snapshot!(stdout(&output), @"1 file would be left unchanged.");
    assert_eq!(stderr(&output), "");
}

#[test]
fn diff_implies_check() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "var x = 1\nvar y=2\nvar z = 3\n",
    )
    .unwrap();

    let output = format(directory.path(), &["--diff", "script.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @"
    would reformat script.gd
    --- script.gd
    +++ script.gd
    @@ -1,3 +1,3 @@
     var x = 1
    -var y=2
    +var y = 2
     var z = 3
    1 file would be reformatted, 0 files would be left unchanged.
    ");
}

#[test]
fn invalid_scripts_are_left_alone() {
    let directory = TempDir::new().unwrap();
    let invalid = "func callbacks():\n\treturn [\n\t\tfunc():\n\t\t\tpass\n\t\t]\n";
    fs::write(directory.path().join("invalid.gd"), invalid).unwrap();
    fs::write(directory.path().join("valid.gd"), "var x=1").unwrap();

    let output = format(directory.path(), &["invalid.gd", "missing.gd", "valid.gd"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    reformatted valid.gd
    1 file reformatted, 2 files left unchanged.
    ");
    insta::assert_snapshot!(stderr(&output), @"
    invalid-dedent: Unindent to column 8 after a multiline lambda doesn't match an enclosing block, expected 0, 4 or 12
     --> invalid.gd:5:1
      |
    3 |         func():
    4 |             pass
    5 |         ]
      | ^^^^^^^^^
      |
      = help: Godot ignores the indentation of brackets when a multiline lambda ends. Move the closing bracket to the end of the lambda's last line, or put a comma after the lambda's last statement

    Cannot open file 'missing.gd': No such file or directory
    ");
    let unchanged = fs::read_to_string(directory.path().join("invalid.gd")).unwrap();
    assert_eq!(unchanged, invalid);
}

#[test]
fn standard_input() {
    let directory = TempDir::new().unwrap();

    let output = format_stdin(directory.path(), &["-"], "if x: pass");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @"
    syntax-error: Expected a declaration in the class body, found `if`
     --> STDIN:1:1
      |
    1 | if x: pass
      | ^^
    ");

    let output = format_stdin(directory.path(), &["-"], "func f(): pass");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "func f():\n\tpass\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn line_endings_and_byte_order_mark_are_kept() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "\u{feff}var x=1\r\nvar y = 2\r\n",
    )
    .unwrap();

    let output = format(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(0));
    let formatted = fs::read_to_string(directory.path().join("script.gd")).unwrap();
    assert_eq!(formatted, "\u{feff}var x = 1\r\nvar y = 2\r\n");
}

#[test]
fn config_file() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("gdformatrc"),
        "use_spaces: 2\nline_length: 12\nexcluded_directories: !!set\n  addons: null\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("addons")).unwrap();
    fs::write(directory.path().join("addons/script.gd"), "var x=1").unwrap();
    fs::create_dir(directory.path().join("scripts")).unwrap();
    let script = directory.path().join("scripts/script.gd");
    fs::write(&script, "var x = [10, 20]\n").unwrap();

    let output = format(directory.path(), &["."]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "reformatted scripts/script.gd\n1 file reformatted, 0 files left unchanged.\n"
    );
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        "var x = [\n  10, 20\n]\n"
    );

    let output = format(
        &directory.path().join("scripts"),
        &["--use-spaces=4", "-l", "100", "script.gd"],
    );

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&script).unwrap(), "var x = [10, 20]\n");
}

#[test]
fn nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "line-length = 12\n\n[format]\nindent-style = \"space\"\nindent-width = 2\n",
    )
    .unwrap();
    fs::write(directory.path().join("gdformatrc"), "use_spaces: 8\n").unwrap();
    let script = directory.path().join("script.gd");
    fs::write(&script, "var x = [10, 20]\n").unwrap();

    let output = format(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        "var x = [\n  10, 20\n]\n"
    );
}

#[test]
fn invalid_nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[format]\nindent-width = 2\n",
    )
    .unwrap();

    let output = format(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .trim_end()
            .ends_with("nagg.toml': Option 'indent-width' needs 'indent-style = \"space\"'")
    );
}

#[test]
fn usage_errors() {
    let directory = TempDir::new().unwrap();

    let output = format(directory.path(), &["--line-length", "wide"]);

    assert_eq!(output.status.code(), Some(2));
}
