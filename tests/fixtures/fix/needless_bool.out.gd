func with_else(a, b):
	return a > b


func without_else(a, b):
	print(a)
	return (a and b)


func opposite(a, b):
	return a != b


func opposite_in_lambda(a):
	return func(b):
		return a is not Node


func one_line(a, b):
	return a in b


func unfixable(a, b):
	if a > b:
		# Comment.
		return true
	return false


func unfixable_opposite(a, b):
	if a and b:
		return false
	return true


func not_certainly_bool(a, b):
	if a:
		return true
	return false


func other_statements(a, b):
	if a > b:
		print(a)
		return true
	return b > a


func same_value(a, b):
	if a > b:
		return true
	return true
