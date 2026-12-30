extends Node


func Name():   pass  # nagg: ignore[function-name]


func OtherName():   pass  # gdlint: ignore=function-name


# The warning is about the header.
@warning_ignore("unused_parameter")
func parameter(value):
	pass


func annotated(a, b):
	@warning_ignore("inference_on_variant")
	var low := min(a, b); var high := max(a, b)
	@warning_ignore("return_value_discarded")
	if low:   high.call()
	if high:
		low.call()
	@warning_ignore("return_value_discarded")
	if range(3).any(func(x): return x > 1):   low.call()
	# nagg: ignore[function-variable-name]
	if low:   var Data = low; print(Data)


@warning_ignore("unused_parameter", "integer_division")
func mixed(value):   print(5 / 2)


@warning_ignore("integer_division")
class Half extends Node:   var half = 5 / 2


# gdlint: ignore=expression-not-assigned
# Another comment
func third(node):   node.hide


func parameters(
	first, second, # nagg: ignore[unused-argument]
):
	pass


func elements(call):
	print(
		[
			call.call(1, 2),  # nagg: ignore[max-line-length]
			3,
		]
	)


# gdlint: ignore=function-name
@rpc("any_peer") func Annotated():
	pass


const WARNING = "inference_on_variant"
# The constant isn't a warning about the header.
@warning_ignore(WARNING)
func constant_warning():   var value := [2].front()
