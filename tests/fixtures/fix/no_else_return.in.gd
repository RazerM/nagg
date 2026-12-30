extends Node


func nested(value: int) -> int:
	if value == 1:
		return 1
	else:
		# Before the inner `if`
		if value == 2:
			return 2
		else:
			print(value)

			return 3
		# After the inner `if`
	# After the outer `if`


func strings_and_brackets(value: int) -> Array:
	if value == 1:
		return []
	else:
		print("""
		Not indentation
""")
		return [
			value,
		func():
			pass,
		]


func one_line(value: int) -> int:
	if value == 1: return 1
	else: return 2


func lambda() -> Callable:
	return (func(value: int) -> int:
		if value == 1:
			return 1
		else:
			return 2)


# Nothing after the `else` can declare the same name.
func declaration_at_the_end(value: int) -> void:
	if value == 1:
		return
	else:
		var other := value
		print(other)


# The loop variable would have the same name as the variable.
func declaration(value: int) -> void:
	if value == 1:
		return
	else:
		var other := value
		print(other)
	for other in 3:
		print(other)


func comment(value: int) -> int:
	if value == 1:
		return 1
	else: # Not one
		return 2


func less_indentation(value: int) -> Array:
	if value == 1:
		return []
	else:
		return [
	value,
		]


func continued_header(value: int) -> int:
	if value == 1:
		return 1
	else \
	:
		return 2


# The `else` belongs to the inner `if`.
func inner(first: bool, second: bool) -> void:
	if first: if second: return
	else: print(first)
