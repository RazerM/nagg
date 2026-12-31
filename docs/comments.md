# Comments

Comments turn off [rules](rules.md) or formatting for part of a script:

```gdscript
# nagg: ignore[unused-argument] The engine calls it like this.
func setup(first, second, third):
	var Data = load_data()  # nagg: ignore[function-variable-name]

# nagg: disable[constant-name]
const gravity = 9.8
# nagg: enable[constant-name]

# nagg: file-ignore[function-name]
```

| Comment                       | Applies to                                                                  |
| ----------------------------- | --------------------------------------------------------------------------- |
| `ignore` on its own line      | The next statement with its annotations. If it has a body, only its header. |
| `ignore` at the end of a line | That line, or all lines of a statement or header that ends there            |
| `disable`                     | The lines up to an `enable` with the same rules and indentation             |
| `file-ignore`                 | The whole script (must not be indented)                                     |

The brackets take one or more comma-separated rule names, and an optional reason
can follow. Use `format` to skip formatting; the formatter leaves the code as it
is and only adjusts its indentation. It can't skip part of a statement, so a
comment inside a statement or at its end applies to the whole statement.

The formatter also leaves a line with several statements as it is, such as
`func f(): pass`, if a comment or `@warning_ignore` would otherwise only apply to
one of them. It keeps the elements of a list on separate lines if a comment
applies to one of them.

When you enable a rule, use `--add-ignore` to suppress existing problems.
For example, `nagg check --select print-call --add-ignore` adds or extends
`ignore` comments for calls to `print` and similar functions. For rules that
apply to the whole script, Nagg adds a `file-ignore` comment.

`--add-ignore` still reports parse errors and problems with the comments
themselves.

[`invalid-suppression-comment`](rules/invalid-suppression-comment.md) and
[`unused-suppression-comment`](rules/unused-suppression-comment.md) check
`# nagg:` comments for mistakes and unused rules.

gdtoolkit's comments still work (`# gdlint: disable=...`, `# gdlint: enable=...`,
`# gdlint: ignore=...`, `# gdformat: off` and `# gdformat: on`) and aren't
checked by those rules.
