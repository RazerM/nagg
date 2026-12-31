func negated(a, b, c):
	print(not a in b, !a in b, not (a in b), !(a in b), not ((a in b)))
	print(not a is Node, !(a is Node), not (a is Node) and b)
	print(not a == b, !(a != b), not (a == b) or c)
	print(not not a in b, not a in b == c)
	print(c and!(a in b)and c, c and!a in b)
	if not a in b and not (b is Node):
		return not (
			a in b
		)
	var lines = not (a
		in b)
	return -(1 if not a in b else 2)


func unfixable(a, b, c):
	print(a == not b in c, a + int(not b in c))
	return not (  # Why
		a in b
	)


func not_negated_tests(a, b, c):
	print(not a not in b, not a is not Node, not a < b, not (a in b in c))
	print(not a, not a.has(b), not (a in b or c), -a in b)
