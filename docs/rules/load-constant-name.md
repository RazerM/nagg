# load-constant-name

## What it does

Checks the names of constants whose value is a call to `load` or `preload`.

By default, they have to be in `PascalCase` or `UPPER_SNAKE_CASE` (with an
optional leading underscore).

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
const coin = preload("coin.tscn")
```

Use instead:

```gdscript
const Coin = preload("coin.tscn")
```

## Options

- [`load-constant-name`](../configuration.md#load-constant-name)
