extends Node


# gdtoolkit only finds the first comparison in an expression.
func compare(a: int, b: int) -> bool:
	if a > 0 and b == b:
		return true
	if not (a + 1) != (a+1):
		return true
	return a == a.x or a == b or 'a' == "a"


func compare_strings() -> bool:
	return ["a", "b"] == ['a""b']


func compare_with_result(a: int) -> bool:
	return a == a == true


func compare_raw_strings(a: String, ar: String) -> bool:
	return [a, r"red"] == [ar, r"ed"]
