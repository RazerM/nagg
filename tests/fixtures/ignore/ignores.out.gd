class_name example  # nagg: ignore[class-name]
extends Node
# nagg: ignore[max-line-length]
## A line of the documentation that is longer than the maximum length, so it needs a comment above it.
## Another line of the documentation that is longer than the maximum length, but needs no comment.

# nagg: ignore[signal-name]
signal Changed  ## Emitted after the change.
const speed = 9.8 # Pixels per second  # nagg: ignore[constant-name]
var Value = 1  # nagg: ignore[class-variable-name]
var Name = not 1 in [1]  # nagg: ignore[class-variable-name, negated-in] It has to be like this.


func Setup(  # nagg: ignore[function-name]
	First,  # nagg: ignore[unused-argument, function-argument-name]
	second):
	var Text = """one
	two""" + str(not second in [1])  # nagg: ignore[unused-variable, function-variable-name, negated-in, max-line-length]
	str(func(): return not second in [1]) \
		.contains("""
		three""")  # nagg: ignore[negated-in]
	# nagg: ignore[function-variable-name, unused-variable, negated-in]
	var Other = not second in [1]
	var length_that_is_nearly_the_maximum = not "a string that makes the line long" in [second, 1]  # nagg: ignore[unused-variable, negated-in, max-line-length]


func one_line(a): return not a in [1]  # nagg: ignore[negated-in]
# nagg: ignore[max-line-length]
# A comment at the very end of the script that is longer than the maximum length and not in a statement.
