# Configuration

Nagg reads its options from `nagg.toml` in the current directory or the nearest
directory above it that has one. For example:

```toml
line-length = 120
exclude = ["addons"]

[check]
extend-select = ["max-returns"]
ignore = ["unused-argument"]
max-returns = 3

[format]
indent-style = "space"
```

Projects without a `nagg.toml` can keep gdtoolkit's config files. `nagg check`
reads `gdlintrc` or `.gdlintrc`, and `nagg format` reads `gdformatrc` or
`.gdformatrc`.

## Top level

These options are for both commands.

#### `exclude`

Names of directories to skip, in addition to `.git`. They are skipped at any
depth, and can't be paths or patterns.

**Default**: `[]`\
**Type**: list of strings

```toml
exclude = ["addons", "generated"]
```

#### `line-length`

How many characters a line can have. The formatter splits longer lines where it
can, and [`max-line-length`](rules/max-line-length.md) reports them if that rule
is on.

**Default**: `100`\
**Type**: integer

```toml
line-length = 120
```

## `[check]`

### Rules

These options choose which [rules](rules.md) are on. Each takes rule names,
category names (`correctness`, `suspicious`, `style`, `formatting`, `pedantic`
or `restriction`), or `ALL`. When both selection and `ignore` match a rule, a
rule name takes precedence over its category, and a category over `ALL`; on a
tie, `ignore` wins.

`nagg check` also accepts `--select`, `--extend-select` and `--ignore`. They
apply after `nagg.toml`: `--extend-select` and `--ignore` adjust the configured
rules, while `--select` replaces them (other config options, including
`per-file-ignores`, still apply).

#### `extend-select`

Rules or categories to turn on in addition to the defaults or `select`.

**Default**: `[]`\
**Type**: list of strings

```toml
[check]
extend-select = ["max-line-length", "pedantic"]
```

#### `ignore`

Rules or categories to turn off.

**Default**: `[]`\
**Type**: list of strings

```toml
[check]
ignore = ["unused-argument"]
```

#### `per-file-ignores`

Rules or categories to turn off for matching scripts. Patterns are matched
against paths relative to the directory containing `nagg.toml` (where `*` also
matches `/`), as well as against the file name alone.

**Default**: `{}`\
**Type**: table of patterns and lists of strings

```toml
[check.per-file-ignores]
"tests/**" = ["unused-argument", "function-name"]
"*_generated.gd" = ["ALL"]
```

#### `select`

Rules or categories to turn on instead of the defaults.

**Default**: `["correctness", "suspicious", "style"]`\
**Type**: list of strings

```toml
[check]
select = ["correctness", "suspicious"]
```

### Rule options

These only take effect when their rule is on.

#### `class-definitions-order`

The order that [`class-definitions-order`](rules/class-definitions-order.md)
expects the members of a class in. The list has to include every kind of member
that your scripts use:

| Name             | Members                                           |
| ---------------- | ------------------------------------------------- |
| `tools`          | `@tool`                                           |
| `classnames`     | `class_name`                                      |
| `extends`        | `extends`, also on the same line as `class_name`  |
| `docstrings`     | Strings used as docstrings                        |
| `signals`        | Signals                                           |
| `enums`          | Enums                                             |
| `consts`         | Constants                                         |
| `staticvars`     | Static variables                                  |
| `exports`        | Non-static variables with an `@export` annotation |
| `pubvars`        | Other public variables                            |
| `prvvars`        | Other private variables (starting with `_`)       |
| `onreadypubvars` | Public `@onready` variables                       |
| `onreadyprvvars` | Private `@onready` variables (starting with `_`)  |
| `others`         | Functions                                         |

**Default**: the order of the table\
**Type**: list of strings

```toml
[check]
extend-select = ["class-definitions-order"]
class-definitions-order = [
  "tools",
  "classnames",
  "extends",
  "docstrings",
  "signals",
  "enums",
  "consts",
  "exports",
  "staticvars",
  "pubvars",
  "prvvars",
  "onreadypubvars",
  "onreadyprvvars",
  "others",
]
```

#### `function-arguments-number`

How many parameters a function can have before
[`function-arguments-number`](rules/function-arguments-number.md) reports it.

**Default**: `10`\
**Type**: integer

```toml
[check]
extend-select = ["function-arguments-number"]
function-arguments-number = 5
```

#### `max-file-lines`

How many lines a script can have before
[`max-file-lines`](rules/max-file-lines.md) reports it.

**Default**: `1000`\
**Type**: integer

```toml
[check]
extend-select = ["max-file-lines"]
max-file-lines = 500
```

#### `max-line-length`

How many characters a line can have before
[`max-line-length`](rules/max-line-length.md) reports it. Use this to allow
longer lines than the formatter makes.

**Default**: the value of [`line-length`](#line-length)\
**Type**: integer

```toml
[check]
extend-select = ["max-line-length"]
max-line-length = 120
```

#### `max-public-methods`

How many public functions a class can have before
[`max-public-methods`](rules/max-public-methods.md) reports it.

**Default**: `20`\
**Type**: integer

```toml
[check]
extend-select = ["max-public-methods"]
max-public-methods = 30
```

#### `max-returns`

How many `return` statements a function can have before
[`max-returns`](rules/max-returns.md) reports it.

**Default**: `6`\
**Type**: integer

```toml
[check]
extend-select = ["max-returns"]
max-returns = 3
```

#### `tab-characters`

How many characters a tab counts as in
[`max-line-length`](rules/max-line-length.md).

**Default**: `1`\
**Type**: integer

```toml
[check]
extend-select = ["max-line-length"]
tab-characters = 4
```

### Names

Every [rule for names](rules.md#names) has an option with the same name. It is a
regular expression that has to match the whole name.

```toml
[check]
signal-name = '[a-z]+(_[a-z]+)*'
```

#### `class-load-variable-name`

**Default**: `'(([A-Z][a-z0-9]*)+|_?[a-z][a-z0-9]*(_[a-z0-9]+)*)'`

#### `class-name`

**Default**: `'([A-Z][a-z0-9]*)+'`

#### `class-variable-name`

**Default**: `'_?[a-z][a-z0-9]*(_[a-z0-9]+)*'`

#### `constant-name`

**Default**: `'_?[A-Z][A-Z0-9]*(_[A-Z0-9]+)*'`

#### `enum-element-name`

**Default**: `'[A-Z][A-Z0-9]*(_[A-Z0-9]+)*'`

#### `enum-name`

**Default**: `'([A-Z][a-z0-9]*)+'`

#### `function-argument-name`

**Default**: `'_?[a-z][a-z0-9]*(_[a-z0-9]+)*'`

#### `function-name`

**Default**: `'(_on_([A-Z][a-z0-9]*)+(_[a-z0-9]+)*|_?[a-z][a-z0-9]*(_[a-z0-9]+)*)'`

#### `function-preload-variable-name`

**Default**: `'(([A-Z][a-z0-9]*)+|_?[a-z][a-z0-9]*(_[a-z0-9]+)*)'`

#### `function-variable-name`

**Default**: `'_?[a-z][a-z0-9]*(_[a-z0-9]+)*'`

#### `load-constant-name`

**Default**: `'(([A-Z][a-z0-9]*)+|_?[A-Z][A-Z0-9]*(_[A-Z0-9]+)*)'`

#### `loop-variable-name`

**Default**: `'_?[a-z][a-z0-9]*(_[a-z0-9]+)*'`

#### `signal-name`

**Default**: `'[a-z][a-z0-9]*(_[a-z0-9]+)*'`

#### `sub-class-name`

**Default**: `'_?([A-Z][a-z0-9]*)+'`

## `[format]`

#### `indent-style`

Whether to indent with tabs or spaces.

**Default**: `"tab"`\
**Type**: `"tab"` or `"space"`

```toml
[format]
indent-style = "space"
```

#### `indent-width`

Number of spaces per indentation level. Requires `indent-style = "space"`.

**Default**: `4`\
**Type**: integer

```toml
[format]
indent-style = "space"
indent-width = 2
```

#### `safety-checks`

Whether to verify that the formatted output parses, keeps the same syntax tree
and comments, and is stable before writing it. On failure, the script is left
unchanged and `nagg format` reports an error.

**Default**: `true`\
**Type**: boolean

```toml
[format]
safety-checks = false
```
