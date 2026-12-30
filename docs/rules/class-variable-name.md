# class-variable-name

## What it does

Checks the names of variables in a class, except for the ones that
[`class-load-variable-name`](class-load-variable-name.md) covers.

By default, they have to be in `snake_case`. A leading underscore is allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
var maxHealth := 3
```

Use instead:

```gdscript
var max_health := 3
```

## Options

- [`class-variable-name`](../configuration.md#class-variable-name)
