# function-name

## What it does

Checks the names of functions that have a body.

By default, they have to be in `snake_case`. A leading underscore is allowed, and
so are the names that Godot gives to signal callbacks, such as
`_on_StartButton_pressed`.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
func TakeDamage():
	health -= 1
```

Use instead:

```gdscript
func take_damage():
	health -= 1
```

## Options

- [`function-name`](../configuration.md#function-name)
