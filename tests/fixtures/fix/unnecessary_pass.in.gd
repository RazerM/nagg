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


# The previous line continues on the line of the `pass`.
func continued() -> void:
	if true:
		print(1); \
		pass
	print(2)


# It also continues after the comment.
func continued_after_comment() -> void:
	if true:
		print(1); \
		# Comment

		pass
	print(2)


# The second line of the string isn't a comment.
func continued_after_string() -> void:
	if true:
		print("""
#"""); \
		pass
	print(2)


# The comment would apply to the variable.
func suppression_comment() -> void:
	pass # gdlint: ignore=function-variable-name
	var Value := 1
	print(Value)
