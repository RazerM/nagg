# unknown-annotation

## What it does

Checks for annotations that Godot 4.8 doesn't have.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
@exported var speed := 3.0
```

Use instead:

```gdscript
@export var speed := 3.0
```
