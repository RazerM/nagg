extends Node

var speed := 1


func hidden_member(speed: int) -> void:
	print(self.speed)


func several_blocks(is_first: bool) -> void:
	if is_first:
		var unused := 1
	else:
		var unused := 2
	if is_first:
		var used := 1
	else:
		var used := 2
		print(used)


# The keys are strings.
func dictionary_keys(speed: int) -> Dictionary:
	var size := 1
	return {speed = 1, size = 2}


# Attributes and node paths aren't uses.
func attributes(speed: int, node: Node) -> void:
	var size := 1
	print(node.speed, $size)


func patterns(event: Variant) -> void:
	match event:
		[var unused, var used]:
			print(used)
		{"position": var used, "unused": [var unused, ..]}:
			print(used)
		[var used, _] when used > 1:
			pass
		[1, var _ignored]:
			pass
		var used:
			pass


func names_in_patterns(event: Variant) -> void:
	match event:
		[speed, var speed]:
			pass
		[var speed, speed]:
			pass
		[var value, var captured, ..]:
			print([1].map(func(value): return value + captured))
		{"floor": var floor, "callback": var callback}:
			var _action := func callback(): return floor(1.5)
		var warning_ignore:
			@warning_ignore("integer_division")
			print(1 / 2)
