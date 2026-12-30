# misplaced-annotation

## What it does

Checks for annotations placed where they aren't allowed, or applied to a
declaration they don't support.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
extends Node
@tool
```

Use instead:

```gdscript
@tool
extends Node
```
