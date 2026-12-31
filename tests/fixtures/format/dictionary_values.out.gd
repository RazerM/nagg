var short = {"array": [1, 2], "lambda": func(value): return value}
var colons = {
	"array": [
		1,
		2,
	],
	"nested": {
		"inner": [
			[
				1,
				2,
			],
			{
				"key": 1,
			}
		],
	},
	"lambda": func(value):
		print(value)
		return value,
	"parentheses": [
		1,
		2,
	],
	"long": [
		"this array fits on a line, but not on the line of its key", "with", "other", "strings"
	],
	"long_lambda": func(value):
		return "this lambda fits on a line, but not on the line of its key" + value,
	"empty": [
		# Nothing yet.
	],
	"match": func(value):
		match value:
			1:
				print(value)
			_:
				pass
}
var equals = {
	array = [
		1,
		2,
	],
	lambda = func(value):
		print(value)
		return value,
}
var comments = {
	"behind":  # Behind a key.
	[
		1,
		2,
	],
	"above":
	# Above a value.
	[
		1,
		2,
	],
	"inside":  # In parentheses.
	[
		1,
		2,
	],
	"bracket": [  # Behind a bracket.
		1,
		2,
	],
}
var splittable = {
	"call": str(
		"this call fits on a line of its own", "but not on the line of its key", "either", "way"
	),
	"chain": (
		some_object.some_method(first_argument).another_method(second).last_method(third, fourth)
	),
	"lambda in chain": some_object.some_method(
		func(value):
			print(value)
			return value,
	),
	"operands": (
		first_operand_of_the_sum + second_operand_of_the_sum + third_operand_of_the_sum + last
	),
	"ternary": (
		some_function_with_a_name(first_argument) if some_condition_that_is_long else another_value
	),
	"constant": (
		SomeClassWithALongName.AnotherClassWithALongName.EvenMoreOfTheseLongNames.A_CONSTANT_IN_IT
	),
	"not": not some_function(
		first_argument_of_the_function, second_argument_of_the_function, last_one
	),
	"await": await some_function(
		first_argument_of_the_function, second_argument_of_the_function, last
	),
	"index": values[some_function(
		first_argument_of_the_function, second_argument_of_the_function, last
	)],
	"comment": (
		# In parentheses.
		first
		+ second
	),
}
var not_splittable = {
	"string": "a long string can't be split, so it stays behind its key even if the line is too long",
	"call": some_function_that_has_a_very_long_name_but_that_does_not_have_any_arguments_to_split_at_all(),
}
var long_key = {
	"a key that is so long that there is enough room for its colon, but not for a bracket after it": [
		1,
		2,
	],
}


func patterns(value) -> void:
	match value:
		{
			"array": [
				1,
				2,
			],
			"rest": {"key": 1, ..},
		}:
			pass
