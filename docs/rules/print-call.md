# print-call

## What it does

Checks for calls to `print`, `print_debug`, `print_rich`, `print_stack`,
`printraw`, `prints` and `printt`. The rule allows `printerr`, `push_error` and
`push_warning`.

## Why is this bad?

Leftover debug output can make warnings and errors harder to spot.

## Example

```gdscript
func jump():
	print("jump ", velocity)
	velocity.y = JUMP_SPEED
```

Use instead:

```gdscript
func jump():
	velocity.y = JUMP_SPEED
```
