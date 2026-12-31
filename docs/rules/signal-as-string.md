# signal-as-string

## What it does

Checks for calls to `emit_signal`, `connect`, `disconnect` and `is_connected`
that pass a signal name as a string or `StringName` literal.

## Why is this bad?

A typo in a string can go unnoticed until the call runs. With `hit.emit(damage)`,
Godot can check the signal name when it loads the script.

## Example

```gdscript
signal hit(damage)


func take_damage(damage):
	emit_signal("hit", damage)
```

Use instead:

```gdscript
signal hit(damage)


func take_damage(damage):
	hit.emit(damage)
```

## Fix

Calls the method on the signal directly. This fix is unsafe because some
signals are created at runtime.

For a call like `emit_signal("hit", damage)`, Nagg skips the fix if the
function also uses the name `hit` on its own. A local variable could hide
the signal.
