extends Node


func short_circuit(is_ready: bool) -> void:
	is_ready and start()
	(is_ready or await start())
	start() if is_ready else null
	1 if start() else 0
	is_ready and start() or is_ready
	start() + 1


func start() -> bool:
	return true
