# loop-mutation

## What it does

Checks for calls such as `erase()` and `insert()` that modify an array or
dictionary during a `for` loop over it. The rule skips calls to `append()`
and changes followed by a `break` or `return` that exits the loop.

## Why is this bad?

Removing an element can cause the loop to skip the next array element or
stop iterating over a dictionary early. Iterate over a copy if you need to
remove elements from the original.

## Example

```gdscript
func remove_dead():
	for enemy in enemies:
		if enemy.health <= 0:
			enemies.erase(enemy)
```

Use instead:

```gdscript
func remove_dead():
	for enemy in enemies.duplicate():
		if enemy.health <= 0:
			enemies.erase(enemy)
```
