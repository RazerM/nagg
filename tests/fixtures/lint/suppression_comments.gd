extends Node

# nagg: file-ignore[unused-argument] Callbacks have to have them.

var LineIgnored := 1  # nagg: ignore[class-variable-name] A reason
var Reported := 1

# nagg: ignore[class-variable-name] A comment can follow.
# This is the next statement.
@export
var NextStatement := [
	1,
]
var ReportedAfterStatement := 1

# nagg: disable[class-variable-name, max-line-length]
var Disabled := 1
var StillDisabled := 1
# nagg: enable[class-variable-name, max-line-length]
var ReportedAfterEnable := 1


# nagg: ignore[function-name, function-argument-name] The body isn't ignored.
func Example(
	First,
	Second,
) -> void:
	var InBody := 1
	print(InBody)


func block() -> void:
	if true:
		# nagg: disable[function-variable-name]
		var UntilEndOfBlock := 1
		print(UntilEndOfBlock)
	var AfterBlock := 1
	print(AfterBlock)


func inside_statement() -> void:
	print([
		# nagg: ignore[comparison-with-itself]
		1 == 1,
		2 == 2,
		3 == 3,  # A comment # nagg: ignore[comparison-with-itself] # Another one
	])


func Wrapped(
	first: int,
) -> void:  # nagg: ignore[function-name]
	var Total: int = max(
		first, # nagg: ignore[function-variable-name]
		first == first,
	)  # nagg: ignore[comparison-with-itself]
	print(Total)


# nagg: ignore[max-returns, unknown-rule, format]
# nagg: ignore
# nagg: ignore[]
# nagg: ignore[max-returns
# nagg: skip[max-returns]
	# nagg: file-ignore[max-returns]
# nagg: enable[max-returns]
var value := 1  # nagg: disable[max-returns]
