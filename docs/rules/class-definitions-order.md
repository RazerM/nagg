# class-definitions-order

## What it does

Checks that the members of a class are in the configured order. Inner classes can
be anywhere.

## Why is this bad?

Members are easier to find when every script uses the same order.

## Example

```gdscript
var health := 3
signal died
```

Use instead:

```gdscript
signal died
var health := 3
```

## Options

- [`class-definitions-order`](../configuration.md#class-definitions-order)
