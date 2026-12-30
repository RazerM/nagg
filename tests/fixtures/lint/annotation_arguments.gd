@tool()
@icon
extends Node

@warning_ignore_start
@export_category
@export_group("Group", "prefix_", "other")

@export("name") var exported := 1
@export_range(10) var ranged := 1
@export_range(0, 10, 1, "or_greater", "or_less") var ranged_with_hints := 1
@export_enum var choice := 1
@export_file var path := ""
@export_file("*.txt", "*.md") var text_path := ""
@export_placeholder var placeholder := ""
@export_custom(PROPERTY_HINT_NONE) var custom := 1
@export_tool_button("Run", "Play", "Other") var button := update


@rpc("any_peer", "call_local", "reliable", 0, 1)
func update() -> void:
	@warning_ignore()
	@export_range(10)
	print(exported)
