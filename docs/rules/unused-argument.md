# unused-argument

## What it does

Checks for function parameters whose name isn't used in the function. Names that
start with an underscore are ignored.

## Why is this bad?

The parameter is either unnecessary or missing from the implementation.

## Example

```gdscript
func _process(delta):
	move()
```

Use instead:

```gdscript
func _process(_delta):
	move()
```
