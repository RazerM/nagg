func with_else(a, b):
	if a > b:
		return true
	else:
		return false


func without_else(a, b):
	print(a)
	if (a and b):
		return true

	return false


func opposite(a, b):
	if a == b:
		return false
	return true


func opposite_in_lambda(a):
	return func(b):
		if a is Node:
			return false
		else:
			return true


func one_line(a, b):
	if a in b: return true
	return false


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
	elif b > a:
		return true
	else:
		return false


func same_value(a, b):
	if a > b:
		return true
	return true
