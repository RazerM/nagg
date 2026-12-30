extends SceneTree


func parentheses(first: int, second: int) -> int:
	var sum := (
		# Above the first operand.
		first
		# Above the second operand.
		+ second
		# Below the operands.
	)
	var single = (
		first
		# Below the only operand.
	)
	var call = (
		absi(first)
		# Below the call.
	)
	if (
		first
		# In a condition.
		and second
	):
		sum += (first + second)  # Behind an operand.
	return sum + single + call


func chains(items: Array) -> Array:
	return (
		items
		# Above a call.
		. filter(func(item): return item)  # Behind a call.
		. map(func(item): return item)
	)


func arguments(items: Array) -> void:
	(
		items
		. append(  # Behind a bracket.
			# Above an argument.
			1
			# Below the last argument.
		)
	)
	print(
		# Instead of arguments.
	)
	print(
		"""first
second"""
	)  # Behind a multiline string.
	var needs_parentheses_because_it_does_not_fit_on_a_line = (
		first_operand_of_the_sum + second_operand_of_the_sum
	)  # Right behind it.
	var values := {
		"key":  # Behind a key.
		# Above a value.
		1,
	}
	items[
		# Above an index.
		0
	] = values


func types(names: Dictionary[String, int]):  # Key
	pass
