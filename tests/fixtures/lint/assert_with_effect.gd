func with_effect(a, file, config):
	assert(config.load("a.cfg") == OK, "Can't load")
	assert(OK == save(a))
	assert(a > 1 and a.erase(1))
	assert(file.store_string("a"))
	assert(await a.finished)


func without_effect(a, file):
	assert(a.size() == 1 and a.has(1))
	assert(file.get_error() == OK)
	assert(FileAccess.get_open_error() == OK)
	assert(a.all(func(b): return b.pop_back() == 1))
	assert(a == OK)
	assert_that(a.erase(1))
