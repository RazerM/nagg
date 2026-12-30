extends Node

var first := load("a.tres")
var raw := load(r"a.tres")
var in_parentheses := load(("a.tres"))
var string_name := load(&"a.tres")
var other := load("b.tres")
var escape := load("\u0061.tres")
var no_escape := load(r"\u0061.tres")
