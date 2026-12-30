# function-preload-variable-name

## What it does

Checks the names of variables in functions whose value is a call to `preload`.

By default, they have to be in `snake_case` (with an optional leading
underscore) or `PascalCase`.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
func spawn():
	var Coin_scene = preload("coin.tscn")
	add_child(Coin_scene.instantiate())
```

Use instead:

```gdscript
func spawn():
	var coin_scene = preload("coin.tscn")
	add_child(coin_scene.instantiate())
```

## Options

- [`function-preload-variable-name`](../configuration.md#function-preload-variable-name)
