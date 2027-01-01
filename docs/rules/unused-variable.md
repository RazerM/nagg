# unused-variable

## What it does

Checks for local variables whose name isn't used in the same function, lambda or
accessor, and for variables in `match` patterns that aren't used in their branch.
Names that start with an underscore are ignored.

## Why is this bad?

The variable is either unnecessary or missing from the code that should use it.

## Example

```gdscript
func area():
	var width := size.x
	return size.x * size.y
```

Use instead:

```gdscript
func area():
	return size.x * size.y
```
