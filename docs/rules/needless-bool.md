# needless-bool

## What it does

Checks for an `if` that turns a boolean expression into a pair of
`return true` and `return false` statements.

## Why is this bad?

A single `return` makes it easier to see when the function returns `true`.

## Example

```gdscript
func is_alive():
	if health > 0:
		return true
	else:
		return false
```

Use instead:

```gdscript
func is_alive():
	return health > 0
```

## Fix

Returns the condition directly, or negates it if the first branch returns
`false`. Nagg skips the fix if it would remove a comment, if the `if` starts
mid-line or if negating the condition would require extra parentheses.
