extends Node


# The header ends on a line without indentation.
func multiline_header(a, b):
	if (
		a
		== """
x"""
	):
		return
	# After the `if`
	print(1)
	if a and b:
		return
	# After the second `if`
	print(2)
	print(
		[
			# In the array
			1,
		]
	)


class Inner:
	func one_line(a, b):
		return a

	# Above the function
	func next():
		pass


class Extended:  # On the header
	extends Node
	var value := 1


class ExtendedOneLine:
	extends Node
	pass  # After the class
