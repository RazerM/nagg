
func foo():
    if true:
        match x:
            1:
                return 'foo'
            _:
                return 'bar'
    else:
        return 'foo'
