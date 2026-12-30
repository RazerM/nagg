# unused-suppression-comment

## What it does

Checks for rules in `# nagg:` comments that have nothing to suppress. Rules that are
off in the config are ignored.

## Why is this bad?

The comment suggests a problem that isn't there, and could hide a real one
introduced later.

## Example

```gdscript
signal health_changed  # nagg: ignore[signal-name]
```

Use instead:

```gdscript
signal health_changed
```

## Fix

Removes the rules from the comment, or the whole comment if no rules are left.

## See also

- [Comments](../comments.md) describes the syntax.
