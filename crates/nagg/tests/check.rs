use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn check(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nagg"))
        .arg("check")
        .args(arguments)
        .env_remove("CLICOLOR_FORCE")
        .current_dir(directory)
        .output()
        .unwrap()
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
fn valid_script() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "pass").unwrap();

    let output = check(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "All checks passed!\n");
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

    let output = check(
        directory.path(),
        &["--extend-select=pedantic", "second.gd", "first.gd"],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "");
    insta::assert_snapshot!(stdout(&output), @"
    class-variable-name: Class-scope variable name `Xx` is not valid
     --> second.gd:1:5
      |
    1 | var Xx = 1
      |     ^^

    class-variable-name: Class-scope variable name `Second` is not valid
     --> first.gd:1:5
      |
    1 | var Second = 1
      |     ^^^^^^
    2 | const third = 1
      |

    class-definitions-order: Definition out of order
     --> first.gd:2:1
      |
    1 | var Second = 1
    2 | const third = 1
      | ^^^^^^^^^^^

    constant-name: Constant name `third` is not valid
     --> first.gd:2:7
      |
    1 | var Second = 1
    2 | const third = 1
      |       ^^^^^

    Found 4 problems.
    ");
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
    insta::assert_snapshot!(stdout(&output), @"
    invalid-dedent: Unindent to column 8 after a multiline lambda doesn't match an enclosing block, expected 0, 4 or 12
     --> script.gd:5:1
      |
    3 |         func():
    4 |             pass
    5 |         ]
      | ^^^^^^^^^
      |
      = help: Godot ignores the indentation of brackets when a multiline lambda ends. Move the closing bracket to the end of the lambda's last line, or put a comma after the lambda's last statement

    Found 1 problem.
    ");
}

/// Tabs are four columns wide, some characters take up two, and the last
/// problem is on the empty line after the final newline.
#[test]
fn code_is_aligned() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "extends Node\n\nfunc jump():\n\t[\"a\", \"跳\"] if 1 == 1 else [\"abc\"]\n\t[\n\t\t1,\n\t\t2,\n\t\t3,\n\t\t4,\n\t\t5,\n\t\t6,\n\t]\n\n\nvar last\n",
    )
    .unwrap();
    fs::write(directory.path().join("unfinished.gd"), "func jump():\n").unwrap();

    let output = check(
        directory.path(),
        &["--extend-select=pedantic", "script.gd", "unfinished.gd"],
    );

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @r#"
    expression-not-assigned: Expression has no effect
     --> script.gd:4:2
      |
    3 | func jump():
    4 |     ["a", "跳"] if 1 == 1 else ["abc"]
      |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    5 |     [
    6 |         1,
      |

    comparison-with-itself: Redundant comparison
     --> script.gd:4:16
      |
    3 | func jump():
    4 |     ["a", "跳"] if 1 == 1 else ["abc"]
      |                    ^^^^^^
    5 |     [
    6 |         1,
      |

    expression-not-assigned: Expression has no effect
      --> script.gd:5:2
       |
     3 |   func jump():
     4 |       ["a", "跳"] if 1 == 1 else ["abc"]
     5 | /     [
     6 | |         1,
     7 | |         2,
     8 | |         3,
    ...  |
    11 | |         6,
    12 | |     ]
       | |_____^

    class-definitions-order: Definition out of order
      --> script.gd:15:1
       |
    15 | var last
       | ^^^^^^^^

    syntax-error: Expected an indented block after the function header, found the end of the file
     --> unfinished.gd:2:1
      |
    1 | func jump():
    2 |
      | ^

    Found 5 problems.
    "#);
}

#[test]
fn problems_with_the_whole_script_have_no_code() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("gdlintrc"), "max-file-lines: 1\n").unwrap();
    fs::write(directory.path().join("script.gd"), "var x\nvar y\n").unwrap();

    let output = check(directory.path(), &["script.gd"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    max-file-lines: File has more than 1 line
     --> script.gd:2:1

    Found 1 problem.
    ");
}

#[test]
fn messages_stay_on_one_line() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "const First = preload(\"a\nb\")\nconst Second = preload(\"a\nb\")\n",
    )
    .unwrap();

    let output = check(
        directory.path(),
        &[
            "--select=duplicated-load",
            "--output-format=concise",
            "script.gd",
        ],
    );

    assert_eq!(output.status.code(), Some(1));
    // `stdout` replaces backslashes on Windows.
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    insta::assert_snapshot!(stdout, @r#"
    script.gd:3:24: duplicated-load: Duplicate load of `"a\nb"`
    Found 1 problem.
    "#);
}

#[test]
fn missing_preload() {
    let directory = TempDir::new().unwrap();
    let project = directory.path().join("game");
    fs::create_dir_all(project.join("enemies")).unwrap();
    fs::create_dir(directory.path().join(".git")).unwrap();
    fs::write(project.join("project.godot"), "config_version=5\n").unwrap();
    fs::write(
        directory.path().join(".gitignore"),
        "/game/generated/\n*.import\n",
    )
    .unwrap();
    fs::write(project.join(".gitignore"), "!kept.import\n").unwrap();
    fs::write(project.join("enemies/.gitignore"), "*.import\n").unwrap();
    fs::write(project.join("🌍.gd"), "").unwrap();
    fs::write(
        project.join("enemies/goblin.gd"),
        r#"const SAME_DIRECTORY = preload("goblin.gd")
const PARENT = preload("../project.godot")
const PROJECT = preload("res://enemies/goblin.gd")
const UID = preload("uid://b4lc1kq0xyz")
const GENERATED = preload("res://generated/tree.gd")
const IMPORTED = preload("res://icon.svg.import")
const LOADED = load("res://missing.gd")
const MISSING = preload("res://goblin.gd")
const MISSING_RELATIVE = preload("orc.gd")
const NOT_IGNORED = preload("res://kept.import")
const ESCAPED = preload('res://king\'s.gd')
const UNICODE = preload("res://enemies/\u0067oblin.gd")
const RAW = preload(r"res://enemies\goblin.gd")
const RAW_MISSING = preload(r"res://enemies\ghost.gd")
const SURROGATES = preload("res://\ud83c\udf0d.gd")
const LONG_ESCAPE = preload("res://\U01f30d.gd")
const EXTRA_SLASH = preload("res:///enemies/goblin.gd")
const NORMALIZED = preload("res://missing/../enemies/goblin.gd")
const GENERATED_RELATIVE = preload("../generated/tree.gd")
const DOUBLE_SLASH = preload("res://enemies//ghost.gd")
const DIRECTORY = preload("res://enemies")
"#,
    )
    .unwrap();
    fs::write(
        directory.path().join("outside.gd"),
        "const A = preload(\"res://a.gd\")\nconst B = preload(\"b.gd\")\n",
    )
    .unwrap();

    let output = check(
        directory.path(),
        &["--select=missing-preload", "--output-format=concise"],
    );

    insta::assert_snapshot!(stdout(&output), @"
    outside.gd:2:19: missing-preload: `b.gd` doesn't exist
    game/enemies/goblin.gd:8:25: missing-preload: `res://goblin.gd` doesn't exist
    game/enemies/goblin.gd:9:34: missing-preload: `orc.gd` doesn't exist
    game/enemies/goblin.gd:10:29: missing-preload: `res://kept.import` doesn't exist
    game/enemies/goblin.gd:11:25: missing-preload: `res://king's.gd` doesn't exist
    game/enemies/goblin.gd:14:29: missing-preload: `res://enemies/ghost.gd` doesn't exist
    game/enemies/goblin.gd:20:30: missing-preload: `res://enemies//ghost.gd` doesn't exist
    game/enemies/goblin.gd:21:27: missing-preload: `res://enemies` is a directory
    Found 8 problems.
    ");
}

#[test]
fn color() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "var x\npass\n").unwrap();
    let check_with = |variable: &str| {
        Command::new(env!("CARGO_BIN_EXE_nagg"))
            .args(["check", "script.gd"])
            .env_remove("NO_COLOR")
            .env_remove("CLICOLOR_FORCE")
            .env(variable, "1")
            .current_dir(directory.path())
            .output()
            .unwrap()
    };

    let output = check_with("CLICOLOR_FORCE");

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output).replace('\u{1b}', "␛"), @"
    ␛[1m␛[31munnecessary-pass:␛[0m [␛[36m*␛[0m] ␛[1mUnnecessary `pass` statement␛[0m
     ␛[1m␛[94m--> ␛[0mscript.gd:2:1
      ␛[1m␛[94m|␛[0m
    ␛[1m␛[94m1␛[0m ␛[1m␛[94m|␛[0m var x
    ␛[1m␛[94m2␛[0m ␛[1m␛[94m|␛[0m pass
      ␛[1m␛[94m|␛[0m ␛[1m␛[91m^^^^␛[0m

    Found 1 problem.
    [␛[36m*␛[0m] 1 fixable with the `--fix` option.
    ");

    let output = check_with("NO_COLOR");

    assert!(!stdout(&output).contains('\u{1b}'));
}

#[test]
fn missing_file() {
    let directory = TempDir::new().unwrap();

    let output = check(directory.path(), &["nonexistent.gd"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "");
    insta::assert_snapshot!(stdout(&output), @"
    io-error: No such file or directory
     --> nonexistent.gd

    Found 1 problem.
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

    let output = check(directory.path(), &[".", "addons", "addons/script.gd"]);

    insta::assert_snapshot!(stdout(&output), @"
    class-variable-name: Class-scope variable name `Xx` is not valid
     --> game/actors/script.gd:1:5
      |
    1 | var Xx = 1
      |     ^^

    Found 1 problem.
    ");
}

#[cfg(unix)]
#[test]
fn unreadable_directories_are_problems() {
    use std::os::unix::fs::PermissionsExt;

    let directory = TempDir::new().unwrap();
    let private = directory.path().join("private");
    fs::create_dir(&private).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
    // The root user can read it anyway.
    if fs::read_dir(&private).is_ok() {
        return;
    }

    let output = check(directory.path(), &["."]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    io-error: Permission denied
     --> private

    Found 1 problem.
    ");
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

    insta::assert_snapshot!(stdout(&output), @"
    max-file-lines: File has more than 2 lines
     --> script.gd:3:1

    class-variable-name: Class-scope variable name `Xx` is not valid
     --> script.gd:3:5
      |
    1 | const lower = 1
    2 | var X = 1
    3 | var Xx = 1
      |     ^^

    Found 2 problems.
    ");
}

#[test]
fn gdlintrc_only_turns_on_opt_in_rules_from_gdtoolkit() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("gdlintrc"),
        "disable:\n  - unnecessary-pass\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "func greet():\n\tprint(not 1 in [])  \n\tpass\n",
    )
    .unwrap();

    let output = check(directory.path(), &["--output-format=concise", "script.gd"]);

    insta::assert_snapshot!(stdout(&output), @"
    script.gd:2:8: negated-in: [*] Use `not in` instead of negating `in`
    script.gd:2:20: trailing-whitespace: [*] Trailing whitespace
    Found 2 problems.
    [*] 2 fixable with the `--fix` option.
    ");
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
        "line-length = 12\nexclude = [\"addons\"]\n\n[check]\nextend-select = [\"max-line-length\"]\nignore = [\"constant-name\"]\nclass-variable-name = \"[A-Z]\"\n",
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
    insta::assert_snapshot!(stdout(&output), @"
    max-line-length: Line is longer than 12 characters
     --> game/script.gd:1:13
      |
    1 | const lower = 1
      |             ^^^
    2 | var X = 1
    3 | var Xx = 1
      |

    class-variable-name: Class-scope variable name `Xx` is not valid
     --> game/script.gd:3:5
      |
    1 | const lower = 1
    2 | var X = 1
    3 | var Xx = 1
      |     ^^

    Found 2 problems.
    ");
}

#[test]
fn unknown_rule_in_nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[check]\nignore = [\"constant-names\"]\n",
    )
    .unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .trim_end()
            .ends_with("nagg.toml': Unknown rule or category 'constant-names' in 'ignore'")
    );
}

#[test]
fn disable_in_nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[check]\ndisable = [\"constant-name\"]\n",
    )
    .unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .trim_end()
            .ends_with("nagg.toml': Unknown option 'disable'; use 'ignore' instead")
    );
}

#[test]
fn arguments_change_the_configured_rules() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[check]\nselect = [\"style\", \"max-file-lines\"]\nignore = [\"constant-name\"]\nmax-file-lines = 1\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("script.gd"),
        "const lower = 1 \nvar Xx = 1\n",
    )
    .unwrap();
    let check_with = |arguments: &[&str]| {
        let output = check(
            directory.path(),
            &[&["--output-format=concise"], arguments].concat(),
        );
        stdout(&output)
    };

    insta::assert_snapshot!(check_with(&[]), @"
    script.gd:2:1: max-file-lines: File has more than 1 line
    script.gd:2:5: class-variable-name: Class-scope variable name `Xx` is not valid
    Found 2 problems.
    ");
    insta::assert_snapshot!(check_with(&["--extend-select=formatting,constant-name", "--ignore=restriction"]), @"
    script.gd:1:7: constant-name: Constant name `lower` is not valid
    script.gd:1:16: trailing-whitespace: [*] Trailing whitespace
    script.gd:2:5: class-variable-name: Class-scope variable name `Xx` is not valid
    Found 3 problems.
    [*] 1 fixable with the `--fix` option.
    ");
    insta::assert_snapshot!(check_with(&["--select=constant-name"]), @"
    script.gd:1:7: constant-name: Constant name `lower` is not valid
    Found 1 problem.
    ");
}

#[test]
fn per_file_ignores() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("nagg.toml"),
        "[check.per-file-ignores]\n\"game/tests/**\" = [\"constant-name\"]\n\"test_*.gd\" = [\"style\"]\n",
    )
    .unwrap();
    fs::create_dir_all(directory.path().join("game/tests/units")).unwrap();
    for name in [
        "game/script.gd",
        "game/test_script.gd",
        "game/tests/units/script.gd",
    ] {
        fs::write(directory.path().join(name), "const lower = 1\nvar Xx = 1\n").unwrap();
    }

    // Patterns are relative to the config file, not the current directory.
    let output = check(
        &directory.path().join("game/tests"),
        &["--output-format=concise", ".."],
    );

    insta::assert_snapshot!(stdout(&output), @"
    ../script.gd:1:7: constant-name: Constant name `lower` is not valid
    ../script.gd:2:5: class-variable-name: Class-scope variable name `Xx` is not valid
    ../tests/units/script.gd:2:5: class-variable-name: Class-scope variable name `Xx` is not valid
    Found 3 problems.
    ");
}

#[test]
fn control_characters_in_nagg_config() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("nagg.toml"), "\"\\u001b[31m\" = 1\n").unwrap();

    let output = check(directory.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    // Not `stderr`, which replaces backslashes on Windows.
    assert!(
        std::str::from_utf8(&output.stderr)
            .unwrap()
            .trim_end()
            .ends_with(r"nagg.toml': Unknown option '\u{1b}[31m'")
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
    let arguments = [
        "--extend-select=trailing-whitespace",
        "--output-format=concise",
        "fixable.gd",
        "invalid.gd",
        "partly_fixable.gd",
    ];

    let output = check(directory.path(), &arguments);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    fixable.gd:2:2: unnecessary-pass: [*] Unnecessary `pass` statement
    fixable.gd:3:10: trailing-whitespace: [*] Trailing whitespace
    invalid.gd:2:5: syntax-error: Expected a name after `var`, found `=`
    partly_fixable.gd:2:1: trailing-whitespace: [*] Trailing whitespace
    partly_fixable.gd:3:5: class-variable-name: Class-scope variable name `Value` is not valid
    Found 5 problems.
    [*] 3 fixable with the `--fix` option.
    ");

    let output = check(directory.path(), &[&["--fix"], &arguments[..]].concat());

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    invalid.gd:2:5: syntax-error: Expected a name after `var`, found `=`
    partly_fixable.gd:3:5: class-variable-name: Class-scope variable name `Value` is not valid
    Found 5 problems (3 fixed, 2 remaining).
    ");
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
    assert_eq!(stdout(&output), "All checks passed!\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn unsafe_fixes() {
    let directory = TempDir::new().unwrap();
    let script = directory.path().join("script.gd");
    fs::write(
        &script,
        "func has(items, item):\n\tpass\n\treturn item in items.keys()\n",
    )
    .unwrap();

    let output = check(directory.path(), &["--output-format=concise"]);

    insta::assert_snapshot!(stdout(&output), @"
    script.gd:2:2: unnecessary-pass: [*] Unnecessary `pass` statement
    script.gd:3:23: unnecessary-keys: Dictionary membership tests don't need `keys()`
    Found 2 problems.
    [*] 1 fixable with the `--fix` option.
    1 fixable with `--fix --unsafe-fixes` (may change script behaviour).
    ");

    let output = check(directory.path(), &["--output-format=concise", "--fix"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    script.gd:2:23: unnecessary-keys: Dictionary membership tests don't need `keys()`
    Found 2 problems (1 fixed, 1 remaining).
    1 fixable with `--fix --unsafe-fixes` (may change script behaviour).
    ");

    let output = check(directory.path(), &["--fix", "--unsafe-fixes"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        "func has(items, item):\n\treturn item in items\n"
    );
}

#[test]
fn problems_are_shown_after_fixing_carriage_returns() {
    let directory = TempDir::new().unwrap();
    let script = directory.path().join("script.gd");
    fs::write(&script, "var x = \"a\r\r\nb\" \r\nvar Bad").unwrap();

    let output = check(
        directory.path(),
        &[
            "--fix",
            "--extend-select=trailing-whitespace",
            "--output-format=concise",
            "script.gd",
        ],
    );

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    script.gd:1:11: trailing-whitespace: Trailing whitespace
    script.gd:3:5: class-variable-name: Class-scope variable name `Bad` is not valid
    Found 3 problems (1 fixed, 2 remaining).
    ");
}

#[test]
fn add_ignore() {
    let directory = TempDir::new().unwrap();
    let script = directory.path().join("script.gd");
    fs::write(&script, "func Jump(height):\r\n\tpass\r\n").unwrap();
    let invalid = directory.path().join("invalid.gd");
    fs::write(&invalid, "var = 2\n").unwrap();

    let output = check(directory.path(), &["--add-ignore"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    syntax-error: Expected a name after `var`, found `=`
     --> invalid.gd:1:5
      |
    1 | var = 2
      |     ^

    Suppressed 2 problems with comments.
    Found 1 problem.
    ");
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        "func Jump(height):  # nagg: ignore[function-name, unused-argument]\r\n\tpass\r\n"
    );
    assert_eq!(fs::read_to_string(&invalid).unwrap(), "var = 2\n");

    let output = check(directory.path(), &["--add-ignore", "script.gd"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "All checks passed!\n");
}

#[test]
fn statistics() {
    let directory = TempDir::new().unwrap();
    fs::write(
        directory.path().join("first.gd"),
        "func Jump(height):\n\tprint(1)\n\tpass\n",
    )
    .unwrap();
    fs::write(directory.path().join("invalid.gd"), "var = 2\n").unwrap();
    fs::write(directory.path().join("second.gd"), "func Run():\n\tpass\n").unwrap();

    let output = check(directory.path(), &["--statistics"]);

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    2 function-name
    1 syntax-error
    1 unnecessary-pass [*]
    1 unused-argument

    Found 5 problems.
    [*] 1 fixable with the `--fix` option.
    ");
}

#[test]
fn github_annotations() {
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("100%, done")).unwrap();
    fs::write(
        directory.path().join("100%, done/script.gd"),
        "var Xx = 1\nfunc has(a, b):\n\treturn (not a\n\t\tin b)\n",
    )
    .unwrap();

    let output = check(
        directory.path(),
        &["--output-format=github", ".", "missing.gd"],
    );

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output), @"
    ::error title=nagg (class-variable-name),file=100%25%2C done/script.gd,line=1,endLine=1,col=5,endColumn=7::100%25, done/script.gd:1:5: class-variable-name: Class-scope variable name `Xx` is not valid
    ::error title=nagg (negated-in),file=100%25%2C done/script.gd,line=3,endLine=4::100%25, done/script.gd:3:10: negated-in: Use `not in` instead of negating `in`
    ::error title=nagg (io-error),file=missing.gd::missing.gd: io-error: No such file or directory
    Found 3 problems.
    [*] 1 fixable with the `--fix` option.
    ");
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
        "description": "Class-scope variable name `Xx` is not valid",
        "check_name": "class-variable-name",
        "fingerprint": "402dacdfb5dcc00829227ae6b9c060b6",
        "severity": "major",
        "location": {
          "path": "script.gd",
          "lines": {
            "begin": 2
          }
        }
      },
      {
        "description": "Class-scope variable name `Xx` is not valid",
        "check_name": "class-variable-name",
        "fingerprint": "db60711b5007ac9079c7097491f01559",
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
fn gitlab_fingerprints_stay_the_same_when_code_moves() {
    let directory = TempDir::new().unwrap();
    let script = directory.path().join("script.gd");
    let arguments = ["--output-format=gitlab", "script.gd"];
    fs::write(&script, "var state\nsignal state\n").unwrap();

    let output = check(directory.path(), &arguments);

    let mut before: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    fs::write(&script, "\nvar state\nsignal state\n").unwrap();

    let output = check(directory.path(), &arguments);

    let mut after: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let before: Vec<_> = before
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|issue| issue["fingerprint"].take())
        .collect();
    let after: Vec<_> = after
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|issue| issue["fingerprint"].take())
        .collect();
    assert_eq!(before, after);
}

#[test]
fn gitlab_report_with_parse_errors() {
    let directory = TempDir::new().unwrap();
    fs::write(directory.path().join("script.gd"), "var = 2\n").unwrap();

    let output = check(
        directory.path(),
        &["--output-format=gitlab", "missing.gd", "script.gd"],
    );

    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stderr(&output), @"
    io-error: No such file or directory
     --> missing.gd

    syntax-error: Expected a name after `var`, found `=`
     --> script.gd:1:5
      |
    1 | var = 2
      |     ^
    ");
    insta::assert_snapshot!(stdout(&output), @r#"
    [
      {
        "description": "Expected a name after `var`, found `=`",
        "check_name": "syntax-error",
        "fingerprint": "b5cc897862a81e498ff2722aa04fafdd",
        "severity": "major",
        "location": {
          "path": "script.gd",
          "lines": {
            "begin": 1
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
    insta::assert_snapshot!(stdout(&output), @"
    class-variable-name: Class-scope variable name `Xx` is not valid
     --> script.gd:1:5
      |
    1 | var Xx = 1
      |     ^^

    Found 1 problem.
    ");
}

#[test]
fn closed_pipes_are_not_an_error() {
    let directory = TempDir::new().unwrap();
    // The problems don't fit in the buffer of a pipe, because the processes of
    // other tests can keep the reader open for a moment.
    fs::write(
        directory.path().join("script.gd"),
        "var Xx = 1\n".repeat(2_000),
    )
    .unwrap();
    let closed_pipe = || {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        writer
    };

    let output = Command::new(env!("CARGO_BIN_EXE_nagg"))
        .args(["check", "script.gd"])
        .current_dir(directory.path())
        .stdout(closed_pipe())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");

    let output = Command::new(env!("CARGO_BIN_EXE_nagg"))
        .args(["check", "--output-format=gitlab", "missing.gd"])
        .current_dir(directory.path())
        .stderr(closed_pipe())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "[]\n");
}

#[test]
fn usage_errors() {
    let directory = TempDir::new().unwrap();

    let output = check(directory.path(), &["--output-format", "xml"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
}
