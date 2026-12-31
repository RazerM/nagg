extends Node

enum State {
	IDLE,  ## Does nothing.
	RUNNING  ## Moves.
}
enum Side { LEFT, RIGHT }  # Not in the documentation


func speed(): return 1 ## In tiles.


func size():
	return 1  # In tiles.


class Hit: var amount := 1 ## Damage.


signal long_signal(attacker: Node, amount: int, position: Vector2, direction: Vector2, is_hit: bool)  ## Hit.
@export var speeds: Array[float] = [  ## Per level.
	1.0,
	2.0,
]
var level = [  ## Current level.
	1,
	2,
]:
	get:
		return level


func long_function(first: int, second: int, third: int, fourth: int, fifth: int, sixth: int):  ## Adds.
	pass


var other = [
	1,
	2,
]  # Not in the documentation
@export_range(0, 100)  # Not in the documentation
var ranged = 5  ## In tiles.
var text = """first
second"""  ## Not in the string.
