# inconsistent-indentation

## What it does

Checks for lines indented with tabs in a script whose first indented line uses
spaces, or spaces in a script whose first indented line uses tabs. Only the
first character of a line counts, and lines inside brackets are ignored unless
they belong to a lambda.

## Why is this bad?

Godot rejects the script.

## See also

- [`mixed-tabs-and-spaces`](mixed-tabs-and-spaces.md) covers lines that have
  both.
