extends Node


func several(value: int) -> int:
	if value == 1:
		return 1
	if value == 2: # Two
		return 2
	if value == 3: return 3
	if value == 4:
		print(value)
	elif value == 5:
		return 5
	return 6


# The `elif` belongs to the inner `if`.
func inner(first: bool, second: bool) -> void:
	if first: if second: return
	elif not second: print(second)
