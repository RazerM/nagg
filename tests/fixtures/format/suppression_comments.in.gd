extends Node

# nagg: ignore[format] The columns line up.
const MATRIX = [
    1,   0,
    0,   1,
]
var formatted   =   1
var ignored     =   1  # nagg: ignore[format]
var multiline   =   [  1,
    2  ]  # nagg: ignore[format]

# nagg: ignore[format]
@export
var annotated   =   1

# nagg: disable[format]
var first       =   1
var second      =   [ 1,2 ]
# nagg: enable[format]
var after       =   1


class Inner   extends   Node:
    # nagg: ignore[format, function-name] Only the header.
    func Header( a,b ):
        print( a,b )

    # nagg: ignore[format]
    func inline( a,b ):   return a+b


func block( a,b ):
    if a:
        # nagg: disable[format]
        print( [ 1,
            2 ], """
    text""" )
        if b:
            print( b )
    print( a )
    # nagg: ignore[format]
    if a :  return
    print( a ) ; print( b )  # nagg: ignore[format]
    print( a )


var parts   =   [
    # nagg: disable[format]
    1,2,
    # nagg: enable[format]
]

# nagg: disable[format]
var one     =   1
# nagg: disable[format, class-variable-name]
var Two     =   2
# nagg: enable[format]
var three   =   3
# nagg: enable[format, class-variable-name]
var four    =   4


func in_lambda(items, other):
	print(func():
		# nagg: ignore[format]
		items.map(func(item):
			return item
		).filter(other)
	, 1)


func parameters(
	first, # nagg: ignore[unused-argument]
	second
):
	var List = [1, 2,] # gdlint: ignore=function-variable-name


@export_range(0, 1) # gdlint: ignore=max-line-length
var ranged = 0


func lambda_parameter(changed):
	changed.connect(func(value): # gdlint: ignore=unused-argument
		pass)
