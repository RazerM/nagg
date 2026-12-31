# negated-equality

## What it does

Checks for `not a == b` and `not a != b`.

## Why is this bad?

A leading `not` makes it easy to misread the comparison. Write `a != b` for
`not a == b` and `a == b` for `not a != b`.

## Example

```gdscript
func is_other_team(player):
	return not player.team == team
```

Use instead:

```gdscript
func is_other_team(player):
	return player.team != team
```

## Fix

Swaps `==` and `!=` and removes the negation. Nagg skips the fix if it
could change the grouping of the expression or remove a line break.
