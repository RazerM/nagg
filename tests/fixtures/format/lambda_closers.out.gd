extends SceneTree


# The array isn't a block, so its bracket can't end the lambda by itself.
func array_in_dictionary() -> Dictionary:
	return {
		"start":
		[
			func(node):
				node.show()
				node.set_process(true),
		]
	}


# The bracket of the call is at the level of the function's block.
func call_in_block(items: Array) -> void:
	items.map(
		func(item):
			print(item)
			return item
	)


func nested_calls(items: Array) -> Array:
	return [
		items.map(
			func(item):
				print(item)
				return items.filter(
					func(other):
						print(other)
						return other == item
				),
		)
	]


func call_on_lambda() -> Array:
	return [
		(
			(func():
				print(1)
				print(2))
			. call()
		),
		1
	]


func last_operand(callback: Callable, items: Array) -> void:
	items.append(
		[
			(
				callback
				if callback
				else func():
					print(1)
					print(2))
		]
	)


func long_statement(items: Array) -> Array:
	return [
		items.map(func(item): return [item, item, item, item, item, item, item, item, item, item])
	]


# Only a line that is indented less ends a `match`.
func ending_in_match(items: Array) -> Array:
	return [
		[
			func(item):
				match item:
					1:
						print(item)
	,
			1
		],
		items.map(
			func(item):
				if item:
					match item:
						_:
							print(item)
	)
	]
