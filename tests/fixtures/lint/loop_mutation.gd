var items = []


func mutations(others, index):
	for item in items:
		if item == 1:
			items.erase(item)
		elif item == 2:
			items.remove_at(0)
	for item in others[index].items:
		match item:
			1:
				others[index].items.pop_front()
			_:
				others[ index ].items.insert(0, item)
	for item in (items):
		for other in others:
			items.erase(other)
			break
	for item in self.items:
		if item > 1:
			self.items.erase(item)
			continue
		break
	for item in items:
		items.erase(item)
		if item > 1:
			continue
		break
	for item in items:
		for other in others:
			items.erase(other)
			match other:
				1:
					break
			return
	for item in items:
		items.erase(item)
		match item:
			1:
				return
			_ when item > 1:
				break
	for item in items:
		if item == 1:
			items.clear()
		elif item == 2:
			items.sort()


func leaves_loop(others):
	for item in items:
		if item == 1:
			items.erase(item)
			break
		if item == 2:
			items.erase(item)
			print(item)
			return
	for item in items:
		for other in others:
			items.erase(other)
			return
	for item in items:
		if item == 1:
			items.erase(item)
		elif item == 2:
			continue
		break
	for item in items:
		items.erase(item)
		if item == 1:
			return
		else:
			break
	for item in items:
		items.erase(item)
		match item:
			1:
				return
			_:
				break
	for item in items:
		for other in others:
			items.erase(other)
			break
		break


func other_collections(others):
	for item in items:
		others.erase(item)
		items.append(item)
	for item in items.duplicate():
		items.erase(item)
	for item in items:
		var remove = func(): items.erase(item)
		remove.call_deferred()


func reverse_string(text: String):
	for character in text:
		text.reverse()
	var letters := "abc"
	for character in letters:
		print(letters.insert(0, character))


func reverse_array(text: Array):
	for item in text:
		text.reverse()


func nested_loops():
	for item in items:
		for other in items:
			items.clear()
	for item in items:
		for other in items:
			items.clear()
			break
	for item in items:
		for other in items:
			items.clear()
		break


func inner_while():
	for item in items:
		items.clear()
		while true:
			if item:
				break
			return
	for item in items:
		items.clear()
		while true:
			return


func call_results():
	for item in items:
		if items.resize(2) != OK:
			break
	for item in items:
		var removed = items.pop_back()
		print(removed)
	for item in items:
		if item:
			continue
		elif items.resize(2) == OK:
			return
		break
	for item in items:
		print(items.pop_front())
		break


func replacement():
	for item in items:
		items = items.duplicate()
		items.sort()
	for item in items:
		if item:
			items = items.duplicate()
			items.clear()
		else:
			items.sort()
	for item in items:
		items = [items.pop_back()]
		items.clear()
