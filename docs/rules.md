# Rules

Choose rules or categories in [`nagg.toml`](configuration.md#rules) or on the
command line. [Comments](comments.md) turn rules off for part of a script.

🛠️ marks rules with automatic fixes. `nagg check --fix` applies safe fixes.
Fixes marked as unsafe on the rule's page may change how a script behaves
and require `--fix --unsafe-fixes`.

## Correctness

Godot can't load scripts with these problems.

On by default.

| Rule                                                                  | Finds                                                            |     |
| --------------------------------------------------------------------- | ---------------------------------------------------------------- | --- |
| [`annotation-arguments-number`](rules/annotation-arguments-number.md) | Annotations with too few or too many arguments                   |     |
| [`duplicated-annotation`](rules/duplicated-annotation.md)             | Annotations used twice, and exports that can't be combined       |     |
| [`duplicated-name`](rules/duplicated-name.md)                         | Names declared twice in a class, enum, parameter list or block   |     |
| [`inconsistent-indentation`](rules/inconsistent-indentation.md)       | Lines using spaces in a tab-indented script, or vice versa       |     |
| [`misplaced-annotation`](rules/misplaced-annotation.md)               | Annotations where they can't be, such as `@tool` after `extends` |     |
| [`misplaced-extends`](rules/misplaced-extends.md)                     | `extends` and `class_name` after other members, or used twice    |     |
| [`missing-preload`](rules/missing-preload.md)                         | Calls to `preload` with missing files                            |     |
| [`not-in-loop`](rules/not-in-loop.md)                                 | `break` and `continue` outside of a loop                         |     |
| [`shadowed-class`](rules/shadowed-class.md)                           | Declarations that reuse a Godot class or built-in type name      |     |
| [`unknown-annotation`](rules/unknown-annotation.md)                   | Annotations that Godot 4.8 doesn't have                          |     |

## Suspicious

Code or [`# nagg:` comments](comments.md) that are likely mistakes.

On by default.

| Rule                                                                  | Finds                                           |     |
| --------------------------------------------------------------------- | ----------------------------------------------- | --- |
| [`comparison-with-itself`](rules/comparison-with-itself.md)           | Comparisons where both sides are the same       |     |
| [`expression-not-assigned`](rules/expression-not-assigned.md)         | Expressions without an effect                   |     |
| [`invalid-suppression-comment`](rules/invalid-suppression-comment.md) | `# nagg:` comments with mistakes                |     |
| [`loop-mutation`](rules/loop-mutation.md)                             | Insertions and removals during iteration        |     |
| [`unreachable-code`](rules/unreachable-code.md)                       | Code that never runs                            |     |
| [`unused-argument`](rules/unused-argument.md)                         | Function parameters that aren't used            |     |
| [`unused-suppression-comment`](rules/unused-suppression-comment.md)   | `# nagg:` comments that don't suppress anything | 🛠️  |
| [`unused-variable`](rules/unused-variable.md)                         | Local variables that aren't used                |     |

## Style

Naming conventions and idiomatic GDScript.

On by default.

| Rule                                            | Finds                                   |     |
| ----------------------------------------------- | --------------------------------------- | --- |
| [`needless-bool`](rules/needless-bool.md)       | Branches that return `true` and `false` | 🛠️  |
| [`negated-equality`](rules/negated-equality.md) | `not a == b` instead of `a != b`        | 🛠️  |
| [`negated-in`](rules/negated-in.md)             | `not a in b` instead of `a not in b`    | 🛠️  |
| [`negated-is`](rules/negated-is.md)             | `not a is B` instead of `a is not B`    | 🛠️  |
| [`unnecessary-keys`](rules/unnecessary-keys.md) | `key in dictionary.keys()`              | 🛠️  |
| [`unnecessary-pass`](rules/unnecessary-pass.md) | `pass` in a block with other statements | 🛠️  |

### Names

Each of these checks one kind of name against a
[pattern](configuration.md#names).

| Rule                                                                        | Checks                                                |     |
| --------------------------------------------------------------------------- | ----------------------------------------------------- | --- |
| [`class-load-variable-name`](rules/class-load-variable-name.md)             | Variables in a class that hold a loaded resource      |     |
| [`class-name`](rules/class-name.md)                                         | Top-level `class_name` declarations                   |     |
| [`class-variable-name`](rules/class-variable-name.md)                       | Other variables in a class                            |     |
| [`constant-name`](rules/constant-name.md)                                   | Constants                                             |     |
| [`enum-element-name`](rules/enum-element-name.md)                           | Enum values                                           |     |
| [`enum-name`](rules/enum-name.md)                                           | Enums                                                 |     |
| [`function-argument-name`](rules/function-argument-name.md)                 | Function parameters                                   |     |
| [`function-name`](rules/function-name.md)                                   | Functions                                             |     |
| [`function-preload-variable-name`](rules/function-preload-variable-name.md) | Variables in functions that hold a preloaded resource |     |
| [`function-variable-name`](rules/function-variable-name.md)                 | Other variables in functions                          |     |
| [`load-constant-name`](rules/load-constant-name.md)                         | Constants that hold a loaded resource                 |     |
| [`loop-variable-name`](rules/loop-variable-name.md)                         | `for` loop variables                                  |     |
| [`signal-name`](rules/signal-name.md)                                       | Signals                                               |     |
| [`sub-class-name`](rules/sub-class-name.md)                                 | Inner classes                                         |     |

## Formatting

Formatting checks that `nagg format` normally handles.

Off by default.

| Rule                                                      | Finds                                    |     |
| --------------------------------------------------------- | ---------------------------------------- | --- |
| [`max-line-length`](rules/max-line-length.md)             | Lines that are too long                  |     |
| [`mixed-tabs-and-spaces`](rules/mixed-tabs-and-spaces.md) | Lines indented with both tabs and spaces |     |
| [`trailing-whitespace`](rules/trailing-whitespace.md)     | Whitespace at the end of a line          | 🛠️  |

## Pedantic

Stricter checks that are a matter of taste or often intentional.

Off by default.

| Rule                                                          | Finds                                             |     |
| ------------------------------------------------------------- | ------------------------------------------------- | --- |
| [`assert-with-effect`](rules/assert-with-effect.md)           | Possible side effects in `assert` conditions      |     |
| [`class-definitions-order`](rules/class-definitions-order.md) | Class members that aren't in the configured order |     |
| [`duplicated-load`](rules/duplicated-load.md)                 | Paths that are loaded more than once              |     |
| [`no-elif-return`](rules/no-elif-return.md)                   | `elif` after branches that return                 | 🛠️  |
| [`no-else-return`](rules/no-else-return.md)                   | `else` after branches that return                 | 🛠️  |
| [`signal-as-string`](rules/signal-as-string.md)               | Signal names in strings                           | 🛠️  |
| [`unchecked-open`](rules/unchecked-open.md)                   | Unchecked results of opening files or directories |     |

## Restriction

Project-specific limits and restrictions.

Off by default.

| Rule                                                              | Finds                                       |     |
| ----------------------------------------------------------------- | ------------------------------------------- | --- |
| [`function-arguments-number`](rules/function-arguments-number.md) | Functions with too many parameters          |     |
| [`max-file-lines`](rules/max-file-lines.md)                       | Scripts with too many lines                 |     |
| [`max-public-methods`](rules/max-public-methods.md)               | Classes with too many public functions      |     |
| [`max-returns`](rules/max-returns.md)                             | Functions with too many `return` statements |     |
| [`print-call`](rules/print-call.md)                               | `print` and similar functions               |     |
