# mixed-tabs-and-spaces

## What it does

Checks for lines indented with both tabs and spaces. Lines that start inside a
string are ignored.

## Why is this bad?

Godot rejects mixed indentation outside brackets, and the indentation looks
different depending on the width of a tab.

## See also

- [`inconsistent-indentation`](inconsistent-indentation.md) covers scripts where
  some lines use tabs and others use spaces.
