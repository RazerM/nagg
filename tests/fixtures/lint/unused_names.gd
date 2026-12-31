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
