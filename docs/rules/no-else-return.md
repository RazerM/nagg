# no-else-return

## What it does

Checks for `else` branches where all other branches always return. Branches that
declare a variable or constant with the same name as one in the surrounding
block are ignored, because the names would conflict.

## Why is this bad?

The code can follow the `if` statement without the extra indentation.

## Example

```gdscript
func describe(health):
	if health == 0:
		return "dead"
	else:
		return "alive"
```

Use instead:

```gdscript
func describe(health):
	if health == 0:
		return "dead"
	return "alive"
```

## Fix

Removes the `else` and the indentation of its code, except in these cases:

- A comment follows the `else:`.
- A variable or constant in the branch could conflict with later code.
- A line in brackets has less indentation than the branch.
