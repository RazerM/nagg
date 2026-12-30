extends Node

@onready
var quoted_segments = [$"First Child"/"Second", $"First"/Second, $First/"Second Child"/Third]
@onready var raw = [$r"First", $First/r"Second"]
@onready var unique = [%"First Child", $First/%"Second Child"]
@onready var spaces = [$First/Second, $"First"/Second]
@onready var comments = [$First/Second, $Third]  # One  # Two
@onready var repeated_comment = [$First/Second, $Third]  # One
