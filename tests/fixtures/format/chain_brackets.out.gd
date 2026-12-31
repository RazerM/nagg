func one_call_before_an_attribute(target: Node, options: Dictionary) -> void:
	target.global_position = (
		get_viewport_rectangle_of(target, options.first, options.second).get_center().x
	)
	target.global_position = get_viewport_rectangle_of(
		target, options.first, options.second
	).position
	target.global_position = options.camera.project_position(
		target.global_position, options.depth
	).abs()
	if (
		options.camera.project_position(target.global_position, options.depth, options.plane, 1).x
		> 1
	):
		pass
	target.global_position = options.camera.project_position(
		target.global_position, options.d
	).lerp(target, 1)
	target.global_position = (
		options.positions_by_name[options.some_long_name_of_a_position_in_here].position
	)


func forced_split(target: Node) -> void:
	target.add_items(
		1,
		2,
	)
	var count = target.add_items(
		1,
		2,
	).size()
	var text = "{name} has {count}".format(
		{
			name = "Goblin",
			count = 2,
		}
	)
	(
		target
		.first(
			1,
			2,
		)
		.second(
			3,
			4,
		)
	)


func other_brackets(first_vector: Vector2, second_vector: Vector2) -> void:
	var direction = (
		first_vector.direction_to(second_vector) + second_vector.direction_to(first_vector)
	).normalized()
	var item = [
		"a long string in an array", "another long string in an array", "and one more of them"
	].pick_random()


func lambda_before_an_attribute(items: Array) -> int:
	return items.filter(
		func(item):
			print(item)
			return item
	).size()
