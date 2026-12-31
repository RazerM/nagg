func unchecked(path):
	var text = FileAccess.open(path, FileAccess.READ).get_as_text()
	var file := FileAccess.open(path, FileAccess.READ)
	print(path)
	print(file.get_line())
	file = FileAccess.open_compressed(path, FileAccess.READ)
	if file.get_length() > 1:
		return text
	var directory = DirAccess.open(path)
	directory.list_dir_begin()


func checked(path):
	var a = FileAccess.open(path, FileAccess.READ)
	if a:
		a.get_line()
	var b = FileAccess.open(path, FileAccess.READ)
	assert(b != null)
	b.get_line()
	var c = FileAccess.open(path, FileAccess.READ)
	if FileAccess.get_open_error() == OK:
		c.get_line()
	var d = FileAccess.open(path, FileAccess.READ)
	var e = path.open(path)
	e.get_line()
	return d
