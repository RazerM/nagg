# unnecessary-keys

## What it does

Checks for `in` and `not in` tests on the result of `keys()`.

## Why is this bad?

`item in inventory` looks up the key directly in the dictionary.
`item in inventory.keys()` copies all the keys into an array, then searches
that array one element at a time.

## Example

```gdscript
func has_item(item):
	return item in inventory.keys()
```

Use instead:

```gdscript
func has_item(item):
	return item in inventory
```

## Fix

Removes `.keys()`. This fix is unsafe because a custom class can define
its own `keys()` method.
