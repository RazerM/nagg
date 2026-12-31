# missing-preload

## What it does

Checks whether files named in `preload()` calls exist. Nagg skips paths
ignored by `.gitignore` because those files may be generated later.

Nagg resolves relative paths from the script's directory. For `res://` paths,
it looks for `project.godot` in that directory and then in each parent. If
it finds no project, it skips those paths.

## Why is this bad?

Godot can't load the script.

## Example

```gdscript
const Player = preload("res://plyer.tscn")
```

Use instead:

```gdscript
const Player = preload("res://player.tscn")
```
