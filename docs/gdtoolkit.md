# Differences from gdtoolkit

## Both commands

- Files are processed in parallel. Messages stay in the order of the files.
- The parser follows Godot, so it accepts scripts that gdtoolkit can't parse and
  rejects some that gdtoolkit accepts, such as those with invalid escapes in
  strings or parameters after a rest parameter.
- Parse errors are called `syntax-error` or `invalid-dedent`, and are shown with
  the code around them.
- Invalid arguments and configs exit with 2 instead of 1.
- Without paths, the commands use the current directory.
- There is no `--dump-default-config`.

## `nagg format`

- `--check` and `--diff` write to standard output instead of standard error. With
  `--diff`, only the diff is there, which `git apply -p0` accepts.
- Multiline lambdas in brackets end in a way that Godot accepts. See
  [below](#multiline-lambdas-inside-brackets).
- Comments stay with the code they are next to in the source. gdtoolkit can move
  a comment into another lambda, or fail because it would lose one. When a list
  is joined into one line, the comments between its elements go behind it, like
  in gdtoolkit.
- Safety checks (`safety_checks` in gdtoolkit) are on by default: the output
  must parse, keep the same syntax tree and comments, and not change if
  formatted again. On failure, the file is left unchanged and the command fails.
  Turn them off with `--fast` or `safety-checks = false`.
- Files are written atomically, so an interrupted run won't leave a file
  half-written.
- Backslashes in raw strings are kept. gdtoolkit removes them from escaped
  quotes, which changes the value.
- Comments in empty brackets are indented, comments after an annotation's
  opening parenthesis stay on that line, and long calls in `match` patterns are
  split.
- Split method and attribute chains have no space after the leading dot
  (`.name()` instead of `. name()`).
- Where gdtoolkit wraps a long expression in parentheses, Nagg can often
  break the line inside a call, even if another call or an attribute follows.
- Nagg can split a call's only argument or an array's only element across lines
  without adding parentheses.
- Binary and hexadecimal prefixes and exponent markers are lowercase
  (`0b101`, `0xFF`, `1e5`). Hexadecimal digits keep their original case.
- Dictionary values start on the same line as their key unless there is a
  comment in between. gdtoolkit puts long values on the next line.

## `nagg check`

- [Some rules](rules.md) are off by default. With a `gdlintrc`, all rules are on
  except those in its `disable` list.
- Parse errors count as problems and are included in the GitLab report.
- Problems are printed to standard output, with a column and the code around
  them. `--output-format concise` prints
  `path:line:column: rule-name: message` instead. The rule names stay the same,
  but messages can be different.
- Problems are sorted by line.
- [`comparison-with-itself`](rules/comparison-with-itself.md) finds comparisons
  anywhere in an expression.
- [`expression-not-assigned`](rules/expression-not-assigned.md) accepts calls
  after `and` and `or`, and in `a if condition else b`.
- [`no-else-return`](rules/no-else-return.md) and
  [`no-elif-return`](rules/no-elif-return.md) don't treat `_ when condition` as
  a branch that always matches.
- [`unnecessary-pass`](rules/unnecessary-pass.md) accepts `pass` in classes that
  otherwise only have `extends`.
- Nagg adds the [`correctness`](rules.md#correctness) rules and the `# nagg:`
  comment rules.

## Multiline lambdas inside brackets

Godot ignores most indentation inside brackets. When a multiline lambda ends,
the next line has to return to the level of an enclosing block, or stay at the
level of the lambda's own body. Brackets don't establish a level.

The [valid input](../tests/fixtures/valid/lambda_in_array.gd) contains a lambda
inside an array in a dictionary. Running `gdformat -s 4 -` on this input with
gdtoolkit 4.8.0 produces the [invalid output](../tests/fixtures/invalid/lambda_in_array.gd).
The bracket on line 11 is indented eight spaces, but Godot only accepts zero,
four or sixteen there. gdtoolkit's `gdparse` and `gdlint` accept that output.

`nagg check` reports the bracket.

```text
invalid-dedent: Unindent to column 8 after a multiline lambda doesn't match an enclosing block, expected 0, 4 or 16
  --> lambda_in_array.gd:11:1
   |
 9 |                 node.show()
10 |                 node.set_process(true)
11 |         ]
   | ^^^^^^^^^
12 |     }
   |
   = help: Godot ignores the indentation of brackets when a multiline lambda ends. Move the closing bracket to the end of the lambda's last line, or put a comma after the lambda's last statement
```

`nagg format` ends the lambda with a comma, after which indentation is free
again.

```gdscript
        "start": [
            func(node):
                node.show()
                node.set_process(true),
        ]
```

Where a comma isn't possible, the bracket goes on the lambda's last line. A
lambda that ends in a `match` is the exception, because only a line with less
indentation ends a `match`.

To check the fixtures with Godot, run these commands from the repository root.

```sh
godot --headless --check-only --script tests/fixtures/valid/lambda_in_array.gd
godot --headless --check-only --script tests/fixtures/invalid/lambda_in_array.gd
```

Check the output for `Unindent doesn't match the previous indentation level`
on the second script only. Godot 4.8 stable can exit with status zero even
when it reports a parse error.

## Known gaps

Godot rejects some scripts that `nagg check` accepts. Nagg doesn't resolve types
or other files, and doesn't check inherited names, annotation argument types,
export/type compatibility, names of built-in types and classes, abstract
functions in a class that isn't `@abstract`, or unbalanced
`@warning_ignore_start` and `@warning_ignore_restore` pairs. It also accepts
repeated dictionary keys, `self` in static functions, `super()` outside of
functions, constructors that return a value, a `_static_init` that isn't static,
and code after a string in a class body. It doesn't report Godot's own warnings
either, some of which are errors by default, such as `@onready` with `@export`.

Nagg rejects some scripts that Godot accepts but doesn't run like they look. In
`if condition: @warning_ignore("return_value_discarded") start()`, Godot calls
`start()` regardless of the condition. The same goes for `static`, annotations
and a lone `extends` in a class on one line.

Nagg rejects a block without a statement in a lambda, such as
`[func(): if true:]`, and a parameter with `=` but no value. Godot accepts both.
