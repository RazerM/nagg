# comparison-with-itself

## What it does

Checks for comparisons where both sides are the same expression.

## Why is this bad?

The result is almost always the same, so one side is probably a mistake.

## Example

```gdscript
func is_above(target):
	return position.x == position.x and position.y < target.y
```

Use instead:

```gdscript
func is_above(target):
	return position.x == target.x and position.y < target.y
```
