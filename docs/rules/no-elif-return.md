# no-elif-return

## What it does

Checks for `elif` branches after branches that always return.

## Why is this bad?

The condition is only checked if the previous branches didn't run, so it can be a
separate `if`.

## Example

```gdscript
func describe(health):
	if health == 0:
		return "dead"
	elif health < 10:
		return "hurt"
	return "fine"
```

Use instead:

```gdscript
func describe(health):
	if health == 0:
		return "dead"
	if health < 10:
		return "hurt"
	return "fine"
```

## Fix

Replaces the `elif` with `if`.
