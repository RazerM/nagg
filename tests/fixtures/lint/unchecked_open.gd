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
	var other = FileAccess.open(path, FileAccess.READ)
	return other.get_line() if path else ""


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
	print(d.get_line() if d else "")
	var e = FileAccess.open(path, FileAccess.READ)
	var f = path.open(path)
	f.get_line()
	return e


func ternaries(path):
	var file = FileAccess.open(path, FileAccess.READ)
	print(file.get_line() if file == null else "")
	file = FileAccess.open(path, FileAccess.READ)
	print("" if file != null else file.get_line())
	file = FileAccess.open(path, FileAccess.READ)
	print("" if not file else file.get_line())
	file = FileAccess.open(path, FileAccess.READ)
	print(file.get_line() if null != file else "")


func last_open(path):
	var first = FileAccess.open(path, FileAccess.READ)
	var second = FileAccess.open(path, FileAccess.READ)
	print(first.get_line() if FileAccess.get_open_error() == OK else "")
	print(second.get_line() if FileAccess.get_open_error() == OK else "")
	var other = FileAccess.open(path, FileAccess.READ)
	print(other.get_line() if DirAccess.get_open_error() == OK else "")
	var directory = DirAccess.open(path)
	print(directory.get_next() if DirAccess.get_open_error() != OK else "")
	var guarded = FileAccess.open(path, FileAccess.READ)
	print(guarded.get_line() if guarded and path else "")
	var inverted = FileAccess.open(path, FileAccess.READ)
	print(inverted.get_line() if inverted == null or path else "")


func reads(path):
	var data = FileAccess.open(path, FileAccess.READ)
	data = data.get_as_text()
	var other = FileAccess.open(path, FileAccess.READ)
	print((other).get_line())
	var file = FileAccess.open(path, FileAccess.READ)
	return { file = file.get_line() }


func reassigned(path, replacement):
	var file = FileAccess.open(path, FileAccess.READ)
	file = replacement
	return file.get_line()
