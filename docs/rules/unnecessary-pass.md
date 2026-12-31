# unnecessary-pass

## What it does

Checks for `pass` in a block that has other statements. `extends`, functions and
inner classes don't make a `pass` in a class unnecessary.

## Why is this bad?

`pass` is only needed where a block would otherwise be empty.

## Example

```gdscript
func jump():
	pass
	velocity.y = JUMP_SPEED
```

Use instead:

```gdscript
func jump():
	velocity.y = JUMP_SPEED
```

## Fix

Removes the `pass`, unless it has an annotation or shares its line with other
code.
