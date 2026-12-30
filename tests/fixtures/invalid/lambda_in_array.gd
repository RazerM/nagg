extends SceneTree


func callbacks() -> Dictionary:
    return {
        "start":
        [
            func(node):
                node.show()
                node.set_process(true)
        ]
    }
