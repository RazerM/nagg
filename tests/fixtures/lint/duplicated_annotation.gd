@tool
@abstract
@icon("res://icon.svg")
@tool
@icon("res://other.svg")
@abstract
extends Node

@export @export var twice := 1
@export_range(0, 9)
@export_storage
var combined := 1
@warning_ignore("unused_private_class_variable")
@warning_ignore("shadowed_global_identifier")
@export
var ignored := 1
@export var next := 1

@onready @onready var label := $Label


@abstract @abstract class Inner:
	@export var first := 1
	@export var second := 2


@rpc
@rpc("any_peer")
func update() -> void:
	pass


@abstract
@abstract
func setup() -> void
