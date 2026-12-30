extends Node

var Ignored := 1  # gdlint: ignore=class-variable-name
var IgnoredByPreviousLine := 1
var Reported := 1

# gdlint: ignore=max-returns, class-variable-name
var AlsoIgnored := 1

# gdlint: disable=class-variable-name
var Disabled := 1
var StillDisabled := 1
# gdlint: enable=class-variable-name
var ReportedAgain := 1
var DisabledFromNextLine := 1  # gdlint: disable=class-variable-name,signal-name
var LastOne := 1
signal Last
# gdlint: enable=class-variable-name
var text := """
# gdlint: disable=class-variable-name
"""
var AfterString := 1
