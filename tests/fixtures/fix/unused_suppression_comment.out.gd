extends Node

var alone := 1
var behind_code := 1
var behind_comment := 1  # One # Two
# nagg: ignore[class-variable-name]
var Several := 1

# nagg: disable[class-variable-name]
var Region := 1
# nagg: enable[class-variable-name]

var unused_region := 1


# nagg: ignore[format]
var formatter   := 1

# nagg: disable[class-variable-name]
var Reordered := 1
# nagg: enable[class-variable-name]


func unused_after_pass() -> void:
	var Value := 1
	print(Value)
