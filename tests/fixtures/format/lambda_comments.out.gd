extends SceneTree


# A comment after the body of an `if` belongs to the statement that follows it.
func between_statements(items: Array) -> Dictionary:
	return {
		"first":
		[
			func(): print(1),
			func(item):
				if item:
					print(item)
				# About the variable.
				var copy = item
				items.append(copy),
			1.5
		],
		"second":
		[
			func():
				print(1)
				print(2),
			func(item):
				if item:
					print(item)
				# About the call.
				items.append(item),
		],
	}


func after_the_last_statement(items: Array) -> Array:
	return [
		func():
			print(1)
			print(2),  # Behind the statement.
			# In the lambda.
		# In the array.
		items.map(
			func(item):
				if item:
					print(item),
					# In the `if`.
				# In the lambda.
		),
		func():
			print(1)
			print(2),
		# Above the last element.
		items
	]


func before_the_bracket() -> Callable:
	return func():
		print(1)
		print(2)
		# In the lambda.
