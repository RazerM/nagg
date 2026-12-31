# Only the first member is in the class.
class Inner:
	var first = 1


var second = 2


class Extended:
	extends Node
	var third = 3


func fourth():
	pass


class Outer:
	class Nested:
		signal fifth

	signal sixth

	class Last:
		extends Node
