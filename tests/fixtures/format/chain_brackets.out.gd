func one_call_before_an_attribute(target: Node, options: Dictionary) -> void:
	target.global_position = (
		get_viewport_rectangle_of(target, options.first, options.second).get_center().x
	)
	target.global_position = get_viewport_rectangle_of(
		target, options.first, options.second
	).position
	target.global_position = (
		options.camera.project_position(target.global_position, options.depth).abs()
	)
	if (
		options.camera.project_position(target.global_position, options.depth, options.plane, 1).x
		> 1
	):
		pass
	target.global_position = (
		options.camera.project_position(target.global_position, options.d).lerp(target, 1)
	)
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
		target.first(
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


func one_line_per_call(actor: Node, template: String) -> void:
	var rotation = (
		actor.skeleton.get_bone_global_pose(actor.bones["hand_left"])
		.basis.get_rotation_quaternion()
	)
	var message = template.replace("{first_name}", str(actor.first_name)).replace(
		"{last_name}", str(actor.last)
	)
	actor.skeleton.get_bone_global_pose(actor.bones["hand_left"]).translated(
		actor.first_offset, actor.second
	)
	var contents = FileAccess.open(
		"res://a/long/path/to/a/file/that/has/no/space/left.txt", FileAccess.READ, 1
	).get_as_text()
	var name = (
		actor.appearance.get_material()
		.resource.texture.get_path()
		.get_file()
		.get_basename()
		.to_snake_case()
	)
	var folder = (
		get_script_of(actor.appearance.material)
		.resource_path.get_base_dir()
		.path_join(actor.name)
		.simplify_path()
	)


func call_after_a_string(item: Item, actor: Node) -> void:
	var short = (
		"{first} and {second}".replace("{first}", str(actor.first))
		.replace("{second}", str(actor.second))
		.to_upper()
	)
	var long = (
		"A long message about {first} and {second} for {name}".replace(
			"{first}", str(actor.first_item)
		)
		.replace("{second}", str(item))
		.to_upper()
	)
	push_error(
		"[Inventory] The item {item} of {actor} either doesn't exist or has been removed before".format(
			[item, actor]
		)
	)


func three_calls(tween: Tween, node: Node, is_reversed: bool) -> void:
	var tweener = (
		tween.tween_property(node, "scale", Vector2.ONE, 0.5)
		.set_trans(Tween.TRANS_SPRING)
		.set_ease(Tween.EASE_IN)
	)
	tween.tween_property(node, "scale", Vector2.ONE, 0.5).set_trans(Tween.TRANS_SPRING).set_ease(
		Tween.EASE_IN_OUT
	)
	(
		tween.tween_property(node, "scale", Vector2.ONE, 0.5)
		.set_trans(Tween.TRANS_SPRING)
		.set_ease(Tween.EASE_IN_OUT)
	)
	var names = [node.first_child, node.second_child].filter(is_visible_in_the_tree).map(
		get_display_name_of_a_node
	)


func only_argument(item: Item, actor: Node) -> void:
	add_child(
		load("res://interface/inventory/panels/item_details.tscn")
		.instantiate()
		.with_item(item)
		.with_actor(actor)
	)
	add_child(
		load("res://interface/inventory/panels/item_details.tscn")
		.instantiate()
		.with_item(item)
		.with_actor(actor),
	)
	add_child(
		(
			load("res://interface/inventory/panels/item_details.tscn")
			.instantiate()
			.with_item(item)
			.with_actor(actor)
		),
		true
	)
	push_error(
		"[Inventory] The item {item} of %s either doesn't exist or has been removed by %s"
		% [actor.display_name, item]
	)
	var totals = [
		item.first_amount_in_the_inventory
		+ item.second_amount_in_the_inventory
		+ item.third_amount_in_the
	]
