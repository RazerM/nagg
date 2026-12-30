# sub-class-name

## What it does

Checks the names of inner classes.

By default, they have to be in `PascalCase`. A leading underscore is allowed.

## Why is this bad?

Consistent names following the [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html#naming-conventions) make it clear what each identifier refers to.

## Example

```gdscript
class inventory_slot:
	var item
```

Use instead:

```gdscript
class InventorySlot:
	var item
```

## Options

- [`sub-class-name`](../configuration.md#sub-class-name)
