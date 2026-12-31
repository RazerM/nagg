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
