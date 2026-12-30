extends Node


func several(value: int) -> int:
	if value == 1:
		return 1
	elif value == 2: # Two
		return 2
	elif value == 3: return 3
	elif value == 4:
		print(value)
	elif value == 5:
		return 5
	return 6


# The `elif` belongs to the inner `if`.
func inner(first: bool, second: bool) -> void:
	if first: if second: return
	elif not second: print(second)
