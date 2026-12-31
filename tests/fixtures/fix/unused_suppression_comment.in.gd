extends Node

# nagg: ignore[class-variable-name]
var alone := 1
var behind_code := 1  # nagg: ignore[class-variable-name] A reason
var behind_comment := 1  # One # nagg: ignore[class-variable-name] # Two
# nagg: ignore[max-line-length, class-variable-name, max-returns, unused-argument]
var Several := 1

# nagg: disable[class-variable-name, max-line-length]
var Region := 1
# nagg: enable[class-variable-name, max-line-length]

# nagg: disable[class-variable-name]
var unused_region := 1
# nagg: enable[class-variable-name]

# nagg: disable[max-line-length] # nagg: enable[max-line-length]
# nagg: ignore[format]
var formatter   := 1

# nagg: disable[class-variable-name, max-returns, max-line-length]
var Reordered := 1
# nagg: enable[max-returns, max-line-length, class-variable-name]


func unused_after_pass() -> void:
	pass # nagg: ignore[function-variable-name]
	var Value := 1
	print(Value)
