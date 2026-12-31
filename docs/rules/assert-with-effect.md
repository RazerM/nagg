# assert-with-effect

## What it does

Checks for possible side effects in `assert` conditions. These include `await`,
calls such as `pop_back()` and `store_string()`, and comparisons such as
`config.load(path) == OK`.

## Why is this bad?

Godot skips `assert` in release builds. In the example below, the game loads
the settings only in debug builds.

## Example

```gdscript
func load_settings():
	var config = ConfigFile.new()
	assert(config.load("user://settings.cfg") == OK)
	return config
```

Use instead:

```gdscript
func load_settings():
	var config = ConfigFile.new()
	var error = config.load("user://settings.cfg")
	assert(error == OK)
	return config
```
