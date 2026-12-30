# duplicated-name

## What it does

Checks for names declared more than once in the same class, enum, parameter list
or block. A block inherits names declared earlier in its enclosing blocks and
functions.

Only names in the same script are checked, so members of a parent class don't
count.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
func total(items: Array) -> int:
	var count := 0
	for item in items:
		var count := item.count
	return count
```

Use instead:

```gdscript
func total(items: Array) -> int:
	var count := 0
	for item in items:
		count += item.count
	return count
```
