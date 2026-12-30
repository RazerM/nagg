extends Node

signal changed(value: int, value: int)

enum State { IDLE, RUNNING, IDLE }
enum { IDLE, RUNNING, RUNNING }

const RUNNING = 1

var changed := 1
var property := 1:
	get:
		var value := 1
		return value
	set(value):
		var value := 2
		property = value


class Inner:
	var changed := 1
	var property := 1

	func State() -> void:
		pass


func State() -> void:
	pass


func parameters(first: int, second: int, first: int) -> void:
	var second := first
	print(second)


# Names of a block that has ended can be used again.
func blocks(changed: int) -> void:
	if changed > 0:
		var inner := 1
		print(inner)
	elif changed < 0:
		var inner := 2
		print(inner)
	for index in changed:
		print(index)
	for index in changed:
		var changed := index
		for index in changed:
			print(index)
	var inner := 3
	var index := 4
	print(inner, index)


func patterns(value: Variant, taken: int) -> void:
	match value:
		[var first, var first]:
			print(first)
		{"key": var first, "other": var taken} when first > taken:
			const first = 1
			print(first)
		var first:
			print(first)


# A lambda has the names around it. Its parameters can hide them.
func lambdas(value: int) -> void:
	var callback := func(value: int, other: int):
		var callback := value + other
		var later := callback
		return later
	var other := func():
		var value := 1
		var callback := value
		return callback
	var later := 1
	print(callback, other, later)
