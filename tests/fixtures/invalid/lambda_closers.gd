extends SceneTree


func closers(items: Array) -> Array:
	return [
		items.map(func(item):
			return item
		),
		items.map(
			func(item):
				return item
			, 1),
	]


# Each lambda reports its own error.
func nested(items: Array) -> Array:
	return [
		items.map(
			func(item):
				return item.map(
					func(inner):
						return inner
					)
			),
	]
