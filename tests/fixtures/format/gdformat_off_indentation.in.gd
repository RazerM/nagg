func position() -> Vector2:
    # gdformat: off
    if true: return Vector2( 1,
                             2 )
    var text = """
    text"""
    # gdformat: on
    return Vector2( 1, 2 )


var not_a_comment = """
# gdformat: off
"""
var after=1
