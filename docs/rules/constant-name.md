# constant-name

## What it does

Checks the names of constants, except for the ones that
[`load-constant-name`](load-constant-name.md) covers.

By default, they have to be in `UPPER_SNAKE_CASE`. A leading underscore is
allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
const maxHealth = 3
```

Use instead:

```gdscript
const MAX_HEALTH = 3
```

## Options

- [`constant-name`](../configuration.md#constant-name)
