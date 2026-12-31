extends Node


# The body would be empty without `pass`.
class Extended extends Node:
	pass


class ExtendedInBody:
	extends Node
	pass


class Members:
	pass
	var value := 1


func loop() -> void:
	pass
	for index: int in 3:
		print(index)
