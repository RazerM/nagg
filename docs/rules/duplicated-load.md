# duplicated-load

## What it does

Checks for paths that are loaded or preloaded more than once.

## Why is this bad?

Loading the same resource path repeatedly duplicates the string and obscures
where it is used. Assign it to a constant once and reuse that.

## Example

```gdscript
var first := preload("coin.tscn").instantiate()
var second := preload("coin.tscn").instantiate()
```

Use instead:

```gdscript
const Coin := preload("coin.tscn")
var first := Coin.instantiate()
var second := Coin.instantiate()
```
