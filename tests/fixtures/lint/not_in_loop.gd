extends Node


func outside(value: int) -> void:
	if value > 0:
		break
	for index in value:
		print(index)
	continue


func inside(value: int) -> void:
	while value > 0:
		value -= 1
		for index in value:
			match index:
				1:
					continue
				2:
					break
		if value == 3:
			break


# A loop doesn't reach into the lambdas in its body.
func lambdas(values: Array) -> void:
	for value in values:
		var callback := func():
			if value:
				break
			for index in 3:
				continue
		callback.call()
		continue
