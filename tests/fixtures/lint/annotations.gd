@tool
@warning_ignore_start("unused_signal")
@icon("res://icon.svg")
@abstract
class_name Annotated
extends Node

@onready
@export_group("Group", "prefix_")
signal pressed(index: int)

@warning_ignore("unused_private_class_variable")
@export_range(0, 9) var valid := 1

@static_unload
@exported var unknown := 1

@export static var shared := 1

@rpc("any_peer") @export var called := 1

@warning_ignore("integer_division")
enum { FIRST }


@export class Inner:
	extends Node
	@icon("res://icon.svg")
	@onready var valid := 1
	@export
	func update() -> void:
		pass


@abstract static func create() -> void


@abstract func setup() -> void


@rpc
func run(value: int) -> void:
	@warning_ignore("integer_division")
	print(value / 2)
	@warning_ignore_start("integer_division")
	@export var local := 1
	@export_group("Group")
	@deprecated
	match local:
		@warning_ignore("integer_division")
		1:
			pass
		@warning_ignore_restore("integer_division")
		2:
			pass


@rpc
