signal hit


func strings(a, b):
	emit_signal("hit")
	emit_signal(&"hit", a, b)
	self.emit_signal( "hit" , a)
	a.b.emit_signal('hit', )
	a.connect("pressed", b.bind(1), CONNECT_ONE_SHOT)
	if a.is_connected("pressed", b):
		a.disconnect("pressed", b)


func unfixable(a):
	emit_signal(
		"hit",
		a
	)


func local_variable(a, hit):
	emit_signal("hit", hit)
	a.emit_signal("hit", hit)


func other_calls(a, b):
	a.emit_signal(b)
	emit_signal("not a name")
	a.connect("localhost")
	hit.connect(b)
	a.hit.emit("hit")
