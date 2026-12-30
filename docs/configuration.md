# Configuration

Nagg reads its options from `nagg.toml` in the current directory or the nearest
directory above it that has one. For example:

```toml
line-length = 120
exclude = ["addons"]

[format]
indent-style = "space"
```

Projects without a `nagg.toml` can keep the config of gdtoolkit. `nagg format`
reads `gdformatrc` or `.gdformatrc`.

## Top level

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
can.

**Default**: `100`\
**Type**: integer

```toml
line-length = 120
```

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
