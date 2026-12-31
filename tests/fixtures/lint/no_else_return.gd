extends Node


# The guard may not hold, so removing the `else` would change what runs.
func guarded_wildcard(value: int, limit: int) -> int:
	if value > 0:
		match value:
			1:
				return 1
			_ when value > limit:
				return 2
	else:
		return 3
	return 4


func wildcard(value: int) -> int:
	if value > 0:
		match value:
			1:
				return 1
			_:
				return 2
	else:
		return 3


func several(value: int) -> int:
	if value == 1:
		return 1
	elif value == 2:
		return 2
	elif value == 3:
		print(value)
	elif value == 4:
		return 4
	else:
		return 5
	return 6


func constants(value: int) -> void:
	const LIMIT := 1
	if value == LIMIT:
		return
	else:
		const LIMIT := 2
		print(LIMIT)


func binding(value: int) -> int:
	if value > 0:
		match value:
			var other:
				return other
	else:
		return 0


func wildcard_in_list(value: int) -> int:
	if value > 0:
		match value:
			1, _:
				return 1
	else:
		return 0
