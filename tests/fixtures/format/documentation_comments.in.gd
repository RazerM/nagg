extends Node

enum State {
	IDLE, ## Does nothing.
	RUNNING ## Moves.
}
enum Side { LEFT, # Not in the documentation
	RIGHT }


func speed(): return 1 ## In tiles.
func size(): return 1 # In tiles.
