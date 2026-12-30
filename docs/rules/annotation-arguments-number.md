# annotation-arguments-number

## What it does

Checks for annotations with too few or too many arguments.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
@export_range(10) var level := 1
```

Use instead:

```gdscript
@export_range(0, 10) var level := 1
```
