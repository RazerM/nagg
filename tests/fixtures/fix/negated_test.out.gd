func negated(a, b, c):
	print(a not in b, a not in b, a not in b, a not in b, a not in b)
	print(a is not Node, a is not Node, a is not Node and b)
	print(a != b, a == b, a != b or c)
	print(not a not in b, a not in b == c)
	print(c and a not in b and c, c and a not in b)
	if a not in b and b is not Node:
		return not (
			a in b
		)
	var lines = (a
		not in b)
	return -(1 if a not in b else 2)


func unfixable(a, b, c):
	print(a == not b in c, a + int(b not in c))
	return not (  # Why
		a in b
	)


func not_negated_tests(a, b, c):
	print(not a not in b, not a is not Node, not a < b, not (a in b in c))
	print(not a, not a.has(b), not (a in b or c), -a in b)
