# Benchmarks

From the repository root, with Git and Python 3.11 or later:

```sh
python3 scripts/benchmarks/setup.py
cargo bench --locked --bench stages
```

Pass `-- lexer`, `-- parser`, `-- linter` or `-- formatter` to time one stage.
The inputs have 12, 57 (the median) and 1,578 lines. Parsing includes lexing.
The lexer alone treats all line breaks inside brackets as insignificant.
Linting and formatting start with a parsed script. Formatting measures one
layout pass.

## Corpus

[setup.py](setup.py) downloads the `.gd` files at fixed revisions of five
MIT-licensed Godot 4 projects into `target/benchmarks/corpus`.

| Project                                                           | Scripts |  Lines |
| ----------------------------------------------------------------- | ------: | -----: |
| [Pixelorama](https://github.com/Orama-Interactive/Pixelorama)     |     244 | 56,215 |
| [Material Maker](https://github.com/RodZill4/material-maker)      |     404 | 56,909 |
| [Godot demos](https://github.com/godotengine/godot-demo-projects) |     456 | 30,227 |
| [Dialogic](https://github.com/dialogic-godot/dialogic)            |     264 | 31,175 |
| [GdUnit4](https://github.com/MikeSchulze/gdUnit4)                 |     505 | 53,588 |

The [43 exclusions](exclude.txt) are the same for every tool. Of 1,916
scripts, gdtoolkit couldn't parse 11 and gdck couldn't parse 14. Nagg parsed
all of them. We also exclude scripts that failed a formatter safety check
and two in a hidden directory that gdstyle skips.
