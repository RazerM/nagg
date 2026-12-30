# not-in-loop

## What it does

Checks for `break` and `continue` outside of a loop. The body of a lambda isn't
part of the loop that the lambda is in.

## Why is this bad?

Godot rejects the script.

## Example

```gdscript
func stop():
	if is_done:
		break
	slow_down()
```

Use instead:

```gdscript
func stop():
	if is_done:
		return
	slow_down()
```
