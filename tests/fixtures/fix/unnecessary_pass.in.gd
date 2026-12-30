extends Node


func several() -> void:
	pass
	print(1)
	pass # Comment
	pass


func same_line() -> void:
	pass; print(1)


# The annotation would apply to the variable.
func annotated() -> void:
	@warning_ignore("unused_variable")
	pass
	var value := 1
