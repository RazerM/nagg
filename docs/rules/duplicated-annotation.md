# duplicated-annotation

## What it does

Checks for annotations that apply to the same thing but can't be used together:
the same one twice, or two exports. Only `@warning_ignore` can be repeated.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
@export @export_range(0, 10) var level := 1
```

Use instead:

```gdscript
@export_range(0, 10) var level := 1
```
