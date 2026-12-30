# function-variable-name

## What it does

Checks the names of variables in functions, except for the ones whose value is a
call to `load` or `preload`.

By default, they have to be in `snake_case`. A leading underscore is allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
func area():
	var Width := size.x
	return Width * size.y
```

Use instead:

```gdscript
func area():
	var width := size.x
	return width * size.y
```

## Options

- [`function-variable-name`](../configuration.md#function-variable-name)
