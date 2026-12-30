# function-argument-name

## What it does

Checks the names of function parameters.

By default, they have to be in `snake_case`. A leading underscore is allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
func heal(Amount):
	health += Amount
```

Use instead:

```gdscript
func heal(amount):
	health += amount
```

## Options

- [`function-argument-name`](../configuration.md#function-argument-name)
