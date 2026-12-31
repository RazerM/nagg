signal hit


func strings(a, b):
	hit.emit()
	hit.emit(a, b)
	self.hit.emit(a)
	a.b.hit.emit()
	a.pressed.connect(b.bind(1), CONNECT_ONE_SHOT)
	if a.pressed.is_connected(b):
		a.pressed.disconnect(b)


func unfixable(a):
	emit_signal(
		"hit",
		a
	)


func local_variable(a, hit):
	emit_signal("hit", hit)
	a.hit.emit(hit)


func other_calls(a, b):
	a.emit_signal(b)
	emit_signal("not a name")
	a.connect("localhost")
	hit.connect(b)
	a.hit.emit("hit")
