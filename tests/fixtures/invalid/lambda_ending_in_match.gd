extends SceneTree


# Only an unindent ends a `match` block.
func match_in_lambda(items: Array) -> void:
	items.map(func(item):
		match item:
			1: print(item))
