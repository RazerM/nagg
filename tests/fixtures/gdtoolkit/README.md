# Fixtures from gdtoolkit

These scripts come from the test suite of
[gdtoolkit](https://github.com/Scony/godot-gdscript-toolkit) 4.8.0 and are
licensed under the MIT license in [`LICENSE`](../../../LICENSE).

- `valid` holds scripts that have to parse, and `invalid` ones that must not.
  gdtoolkit rejects `chained_comparison.gd`, but Godot parses it. Godot rejects
  the scripts that gdtoolkit keeps in `potential-godot-bugs` because of an
  invalid unindent, `match` in a one-line lambda, a call on a cast and a
  parenthesised list, so those four are in `invalid`.
- `format` holds pairs of an unformatted (`.in.gd`) and a formatted
  (`.out.gd`) script.
- `lint` holds the snippets that the linter tests check, one per file.
