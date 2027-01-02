extends Node

var callback := func NotChecked(BadArgument, _unused):
	var BadVariable := 1
	var unused := 2
	var Scene := preload("scene.tscn")
	for BadLoop in 3:
		print(BadVariable, BadLoop, Scene)

var value: int:
	get:
		var BadVariable := 1
		return BadVariable
	set(BadParameterIsIgnored):
		var unused := 1
		value = BadParameterIsIgnored


# Godot rejects the expression pattern, but only the inner match binds unused.
func nested_match(event: Variant) -> void:
	match event:
		(func():
			match event:
				var unused:
					pass
		):
			pass
