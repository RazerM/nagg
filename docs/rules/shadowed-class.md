# shadowed-class

## What it does

Checks for class names and members that reuse the name of a Godot class or
built-in type, such as `Sky` or `Color`. This includes values of unnamed
enums. The rule skips functions and local variables.

## Why is this bad?

Godot can't load the script.

## Example

```gdscript
enum Sky { CLEAR, CLOUDY }
```

Use instead:

```gdscript
enum Weather { CLEAR, CLOUDY }
```
