# negated-in

## What it does

Checks for `not a in b`.

## Why is this bad?

In `a not in b`, it's clear that `not` negates the membership test.

## Example

```gdscript
func pick_up(item):
	if not item in inventory:
		inventory.append(item)
```

Use instead:

```gdscript
func pick_up(item):
	if item not in inventory:
		inventory.append(item)
```

## Fix

Rewrites the test with `not in`. Nagg skips the fix if it could change
the grouping of the expression or remove a line break.
