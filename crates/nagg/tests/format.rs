use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

fn format(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("format")
        .args(arguments)
        .env_remove("CLICOLOR_FORCE")
        .current_dir(directory)
        .output()
        .unwrap()
}

fn format_stdin(directory: &Path, arguments: &[&str], input: impl AsRef<[u8]>) -> Output {
    let mut process = Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("format")
        .args(arguments)
        .env_remove("CLICOLOR_FORCE")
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
        .write_all(input.as_ref())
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
        output
            .replace('\\', "/")
            .replace(
                "The system cannot find the file specified.",
                "No such file or directory",
            )
            .replace("Access is denied.", "Permission denied")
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
    Reformatted: first.gd
    1 file reformatted, 1 file left unchanged
    ");
    assert_eq!(stderr(&output), "");
    let first = fs::read_to_string(directory.path().join("first.gd")).unwrap();
    assert_eq!(first, "var x = 1\n");
}

#[test]
fn read_only_files_are_left_alone() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("script.gd");
    fs::write(&path, "var x=1").unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();

    let output = format(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @"
    io-error: Permission denied
     --> script.gd
    ");
    assert_eq!(fs::read_to_string(&path).unwrap(), "var x=1");
}

#[test]
fn check_leaves_files_alone() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("first.gd"), "var x=1").unwrap();
    fs::write(directory.path().join("second.gd"), "var x = 1\n").unwrap();

    let output = format(directory.path(), &["--check", "first.gd", "second.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "");
    insta::assert_snapshot!(stdout(&output), @"
    Would reformat: first.gd
    1 file would be reformatted, 1 file already formatted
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
    insta::assert_snapshot!(stdout(&output), @"1 file already formatted");
    assert_eq!(stderr(&output), "");
}

#[test]
fn diff_has_slashes_in_paths() {
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("scripts")).unwrap();
    fs::write(directory.path().join("scripts/script.gd"), "var x=1\n").unwrap();

    let output = format(directory.path(), &["--diff", "."]);

    assert_eq!(output.status.code(), Some(1));
    // Not `stdout`, which replaces backslashes on Windows.
    insta::assert_snapshot!(std::str::from_utf8(&output.stdout).unwrap(), @"
    --- scripts/script.gd
    +++ scripts/script.gd
    @@ -1 +1 @@
    -var x=1
    +var x = 1
    ");
}

#[test]
fn repeated_paths_are_formatted_once() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "var x=1\n").unwrap();

    let output = format(
        directory.path(),
        &["--check", "script.gd", "./script.gd", "."],
    );

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    Would reformat: script.gd
    1 file would be reformatted
    ");
}

#[cfg(unix)]
#[test]
fn diff_has_the_target_of_a_linked_directory() {
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(directory.path().join("target/script.gd"), "var x=1\n").unwrap();
    std::os::unix::fs::symlink("target", directory.path().join("link")).unwrap();

    let output = format(directory.path(), &["--diff", "link", "target"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    --- target/script.gd
    +++ target/script.gd
    @@ -1 +1 @@
    -var x=1
    +var x = 1
    ");
}

#[cfg(unix)]
#[test]
fn a_link_outside_of_the_current_directory_is_the_same_script() {
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("current")).unwrap();
    fs::write(directory.path().join("target.gd"), "var x = 1\n").unwrap();
    std::os::unix::fs::symlink("target.gd", directory.path().join("link.gd")).unwrap();

    let output = format(
        &directory.path().join("current"),
        &["--check", "../link.gd", "../target.gd"],
    );

    assert!(output.status.success());
    insta::assert_snapshot!(stdout(&output), @"1 file already formatted");
}

#[cfg(unix)]
#[test]
fn diff_has_the_target_of_a_link() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("target.gd"), "var x=1\n").unwrap();
    std::os::unix::fs::symlink("target.gd", directory.path().join("link.gd")).unwrap();

    let output = format(directory.path(), &["--diff", "."]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    --- target.gd
    +++ target.gd
    @@ -1 +1 @@
    -var x=1
    +var x = 1
    ");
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
    insta::assert_snapshot!(stderr(&output), @"1 file would be reformatted");
    insta::assert_snapshot!(stdout(&output), @"
    --- script.gd
    +++ script.gd
    @@ -1,3 +1,3 @@
     var x = 1
    -var y=2
    +var y = 2
     var z = 3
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
    Reformatted: valid.gd
    1 file reformatted, 2 files failed to format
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

    io-error: No such file or directory
     --> missing.gd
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

    let output = format_stdin(directory.path(), &["-"], b"var x = \"\xff\"");

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @"
    io-error: invalid utf-8 sequence of 1 bytes from index 9
     --> STDIN
    ");

    let output = format_stdin(directory.path(), &["-"], "func f(): pass");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "func f():\n\tpass\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn standard_input_is_checked() {
    let directory = TempDir::new().unwrap();

    let output = format_stdin(directory.path(), &["--check", "-"], "var x=1\n");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(stderr(&output), "");

    let output = format_stdin(directory.path(), &["--diff", "-"], "var x=1\n");

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    --- STDIN
    +++ STDIN
    @@ -1 +1 @@
    -var x=1
    +var x = 1
    ");

    let output = format_stdin(directory.path(), &["--check", "-"], "var x = 1\n");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "");
}

#[test]
fn deeply_nested_input_reports_a_syntax_error() {
    let directory = TempDir::new().unwrap();
    let input = format!("var value = {}0{}\n", "(\n".repeat(5000), ")".repeat(5000));

    let output = format_stdin(directory.path(), &["-"], &input);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    insta::assert_snapshot!(stderr(&output), @"
    syntax-error: Too many nested blocks or expressions
       --> STDIN:400:1
        |
    398 | (
    399 | (
    400 | (
        | ^
    401 | (
    402 | (
        |
    ");
}

/// Neither the brackets nor the attributes are too many on their own.
#[test]
fn chains_in_nested_brackets_report_a_syntax_error() {
    let directory = TempDir::new().unwrap();
    let chain = format!("){}", ".b".repeat(1000));
    let input = format!("var value = {}a{}\n", "(".repeat(350), chain.repeat(350));

    let output = format_stdin(directory.path(), &["-"], &input);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert!(stderr(&output).contains("Too many nested expressions or operators"));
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

/// `git apply` ignores added lines that the header of a hunk doesn't count.
#[test]
fn diff_counts_repeated_lines() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "var x=1\nvar x = 1\n\n\n",
    )
    .unwrap();

    let output = format(directory.path(), &["--diff", "script.gd"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    --- script.gd
    +++ script.gd
    @@ -1,4 +1,2 @@
    -var x=1
     var x = 1
    -
    -
    +var x = 1
    ");
}

#[test]
fn diff_with_color() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "var x = 1\r\nvar y=2\r\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_nagg"))
        .args(["format", "--diff", "script.gd"])
        .env_remove("NO_COLOR")
        .env("CLICOLOR_FORCE", "1")
        .current_dir(directory.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output).replace('\u{1b}', "␛").replace('\r', "␍"), @"
    ␛[31m--- script.gd␛[0m
    ␛[32m+++ script.gd␛[0m
    ␛[36m@@ -1,2 +1,2 @@␛[0m
     var x = 1␍
    ␛[31m-var y=2␛[0m␍
    ␛[32m+var y = 2␛[0m␍
    ");
}

#[test]
fn diff_has_the_line_endings_of_the_script() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "\u{feff}var x = 1\r\nvar y=2\r\n",
    )
    .unwrap();
    fs::write(directory.path().join("mixed.gd"), "var y=2\r\nvar z = 3\n").unwrap();
    fs::write(directory.path().join("string.gd"), "var x=\"a\rb\"\n").unwrap();

    let output = format(
        directory.path(),
        &["--diff", "script.gd", "mixed.gd", "string.gd"],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "--- script.gd\n+++ script.gd\n@@ -1,2 +1,2 @@\n \u{feff}var x = 1\r\n-var y=2\r\n+var y = 2\r\n\
         --- mixed.gd\n+++ mixed.gd\n@@ -1,2 +1,2 @@\n-var y=2\r\n+var y = 2\n var z = 3\n\
         --- string.gd\n+++ string.gd\n@@ -1 +1 @@\n-var x=\"a\rb\"\n+var x = \"a\rb\"\n"
    );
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
        "Reformatted: scripts/script.gd\n1 file reformatted\n"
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
