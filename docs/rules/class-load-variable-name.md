# class-load-variable-name

## What it does

Checks the names of variables in a class whose value is a call to `load` or
`preload`.

By default, they have to be in `snake_case` (with an optional leading
underscore) or `PascalCase`.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
var Coin_scene = load("coin.tscn")
```

Use instead:

```gdscript
var coin_scene = load("coin.tscn")
```

## Options

- [`class-load-variable-name`](../configuration.md#class-load-variable-name)
