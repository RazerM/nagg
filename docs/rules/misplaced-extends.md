# misplaced-extends

## What it does

Checks for `extends` and `class_name` after other members of a class, and for
classes that have either of them twice.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
signal pressed
extends Node
```

Use instead:

```gdscript
extends Node
signal pressed
```

## See also

- [`misplaced-annotation`](misplaced-annotation.md) covers annotations that are
  before `extends` but belong after it.
