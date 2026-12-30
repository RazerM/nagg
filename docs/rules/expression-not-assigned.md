# expression-not-assigned

## What it does

Checks for expression statements without an effect.

## Why is this bad?

The result is discarded. The statement is either unnecessary or missing an
assignment or a call.

## Example

```gdscript
func hide_all():
	nodes.hide
```

Use instead:

```gdscript
func hide_all():
	nodes.hide()
```
