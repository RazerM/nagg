func f(x):
	return [- 1, -1, + 1, - 2 ** 2, -2 ** 2, - 2 [0], - - 2 ** 2, x -1, x - - 2 ** 2, - x ** 2]


# Godot reads `+0x20` as 0.
func other_bases():
	return [+ 0x20, - 0b10, - 9223372036854775808]
