# class-name

## What it does

Checks names declared with `class_name`. Names with `extends` on the same line
aren't checked.

By default, they have to be in `PascalCase`.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
class_name health_bar
```

Use instead:

```gdscript
class_name HealthBar
```

## Options

- [`class-name`](../configuration.md#class-name)
