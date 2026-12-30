extends Node

enum State {
	IDLE,  ## Does nothing.
	RUNNING  ## Moves.
}
enum Side { LEFT, RIGHT }  # Not in the documentation


func speed(): return 1 ## In tiles.


func size():
	return 1  # In tiles.
