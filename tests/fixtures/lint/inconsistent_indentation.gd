extends Node


func tabs(value: int) -> void:
	if value > 0:
		print(value)


func spaces(value: int) -> void:
    if value > 0:
        print(value)


# Indentation inside brackets is free, except in the body of a lambda.
func brackets() -> void:
	print(
        1,
        """
    2
    """,
        func(value):
            print(value)
            return value,
    )
    # Comments and blank lines are ignored.
    
	print(3)
