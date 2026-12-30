# signal-name

## What it does

Checks the names of signals.

By default, they have to be in `snake_case`, without a leading underscore.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
signal HealthChanged
```

Use instead:

```gdscript
signal health_changed
```

## Options

- [`signal-name`](../configuration.md#signal-name)
