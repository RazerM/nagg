# loop-variable-name

## What it does

Checks the names of `for` loop variables.

By default, they have to be in `snake_case`. A leading underscore is allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
func show_all():
	for Child in get_children():
		Child.show()
```

Use instead:

```gdscript
func show_all():
	for child in get_children():
		child.show()
```

## Options

- [`loop-variable-name`](../configuration.md#loop-variable-name)
