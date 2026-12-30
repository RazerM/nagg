# enum-name

## What it does

Checks the names of enums.

By default, they have to be in `PascalCase`.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
enum damage_type { FIRE, ICE }
```

Use instead:

```gdscript
enum DamageType { FIRE, ICE }
```

## Options

- [`enum-name`](../configuration.md#enum-name)
