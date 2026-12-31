func after_return(a):
	if a:
		return
		print(a)
		print(a)
	return a

	# Comment.
	@warning_ignore("integer_division")
	var b = 1 / 2


func after_branches(a):
	for b in a:
		if b:
			continue
		else:
			break
		print(b)
	match a:
		1:
			return 1
		_:
			return 2
	return 3


func after_lambda(a):
	a.call(func():
		return
		print(a))
	return


func reachable(a):
	while true:
		if a:
			break
	if a:
		return 1
	elif a.b:
		return 2
	match a:
		1:
			return 1
	return 3
	pass
