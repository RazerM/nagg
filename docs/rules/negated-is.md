# negated-is

## What it does

Checks for `not a is B`.

## Why is this bad?

In `a is not B`, it's clear that `not` negates the type check.

## Example

```gdscript
func hit(body):
	if not body is Enemy:
		return
	body.health -= 1
```

Use instead:

```gdscript
func hit(body):
	if body is not Enemy:
		return
	body.health -= 1
```

## Fix

Rewrites the test with `is not`. Nagg skips the fix if it could change
the grouping of the expression or remove a line break.
