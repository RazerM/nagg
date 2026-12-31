class_name example
extends Node
## A line of the documentation that is longer than the maximum length, so it needs a comment above it.
## Another line of the documentation that is longer than the maximum length, but needs no comment.

signal Changed  ## Emitted after the change.
const speed = 9.8 # Pixels per second
var Value = 1  # nagg: ignore[class-variable-name]
var Name = not 1 in [1]  # nagg: ignore[class-variable-name] It has to be like this.


func Setup(
	First,
	second):
	var Text = """one
	two""" + str(not second in [1])
	str(func(): return not second in [1]) \
		.contains("""
		three""")
	# nagg: ignore[function-variable-name]
	var Other = not second in [1]
	var length_that_is_nearly_the_maximum = not "a string that makes the line long" in [second, 1]


func one_line(a): return not a in [1]
# A comment at the very end of the script that is longer than the maximum length and not in a statement.
