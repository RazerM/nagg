# enum-element-name

## What it does

Checks the names of enum values.

By default, they have to be in `UPPER_SNAKE_CASE`, without a leading underscore.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
enum DamageType { Fire, Ice }
```

Use instead:

```gdscript
enum DamageType { FIRE, ICE }
```

## Options

- [`enum-element-name`](../configuration.md#enum-element-name)
