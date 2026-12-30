extends SceneTree


# The line after a lambda body can return to any enclosing block or stay at the
# body's own level. Once the body has ended, indentation is free again.
func closers(items: Array) -> Array:
	return [
		items.map(func(item):
			return item
	),
		items.map(func(item):
			return item
			),
		items.map(func(item):
			return item),
		items.map(
			func(item):
				return item,
				),
		items.map(func(item):
			return item
),
	]


# Brackets inside a lambda body belong to the lambda's block.
func nested(items: Array) -> Array:
	return [
		items.map(
			func(item):
				var wrapped := [
						item,
				]
				return wrapped.map(func(inner):
					return inner
				)
	),
	]


# A lambda on one line can hold any statement other than `match`.
func one_line(items: Array) -> void:
	items.map(func(item): if item: print(item))
	items.map(func(item):
		match item:
			1: print(item)
	)
