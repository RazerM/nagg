func keys(a, b, c):
	print(a in b, a not in b.c, a in (b), a in {1: 2})
	return a in b[c] and (a
		in b)


func unfixable(a, b):
	return (a in b  # Why
		.keys())


func other_calls(a, b):
	for key in b.keys():
		print(key)
	print(a in b.values(), a in keys(a, b, b), a in b.keys(1), a == b.keys(), a in b.keys)
