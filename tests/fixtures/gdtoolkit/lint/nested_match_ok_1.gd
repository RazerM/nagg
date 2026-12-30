
func foo():
    if true:
        match x:
            1:
                return 'foo'
            _:
                var _a = 'bar'
    else:
        return 'foo'

func foo():
    if true:
        match x:
            1:
                return 'foo'
            2:
                var _a = 'bar'
            _:
                return 'foo'
    else:
        return 'bar'

func foo():
    if true:
        match x:
            1:
                return 'foo'
            2:
                return 'bar'
    else:
        return 'foo'
