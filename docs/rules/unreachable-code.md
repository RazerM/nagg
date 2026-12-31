# unreachable-code

## What it does

Checks for statements after `return`, `break` or `continue` in the same block.
It also checks code after an `if` or `match` when every possible path exits
the block.

## Why is this bad?

An early `return` can skip work the function needs to do, such as updating
the health bar.

## Example

```gdscript
func heal(amount):
	return health + amount
	update_health_bar()
```

Use instead:

```gdscript
func heal(amount):
	update_health_bar()
	return health + amount
```
