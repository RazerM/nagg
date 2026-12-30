# invalid-suppression-comment

## What it does

Checks for mistakes in `# nagg:` comments, such as unknown rules, a missing
bracket, or `disable` without `enable`.

## Why is this bad?

The comment doesn't do what it seems to do.

## Example

```gdscript
# nagg: ignore[signal-names]
signal HealthChanged
```

Use instead:

```gdscript
# nagg: ignore[signal-name]
signal HealthChanged
```

## See also

- [Comments](../comments.md) describes the syntax.
