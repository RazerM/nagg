# unchecked-open

## What it does

Checks for code that uses a file or directory without first testing whether
it opened successfully.

## Why is this bad?

`FileAccess.open()` and `DirAccess.open()` return `null` on failure. Calling
a method on `null` causes a runtime error.

## Example

```gdscript
func read_scores():
	var file = FileAccess.open("user://scores.txt", FileAccess.READ)
	return file.get_as_text()
```

Use instead:

```gdscript
func read_scores():
	var file = FileAccess.open("user://scores.txt", FileAccess.READ)
	if file == null:
		return ""
	return file.get_as_text()
```
