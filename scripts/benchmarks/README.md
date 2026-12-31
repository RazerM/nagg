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

## Command line

The README shows Nagg at `878b8ac`, gdck 0.8.0 and gdstyle 0.8.1 (release
builds with Rust 1.99.1), and gdtoolkit 4.8.0 on CPython 3.12.3. The machine
was a Scaleway COMPUTE3-X8C-16G with eight AMD EPYC 9555P vCPUs, 16 GiB of RAM
and Ubuntu 24.04.5.

After setup, with hyperfine 2.0.0 on `PATH`:

```sh
cargo build --locked --release
cargo install --locked --git https://github.com/eth0net/gdck --rev 4fe3343828b13bf213941c7ec8345269b7b89f29 gdck
cargo install --locked --git https://github.com/atelico/gdstyle --rev 9a6426c1bed5b72777ae86afdc9464a6d8a0177e gdstyle
python3 -m venv target/benchmarks/venv
. target/benchmarks/venv/bin/activate
python -m pip install gdtoolkit==4.8.0
python -B scripts/benchmarks/run.py
python -B scripts/benchmarks/graph.py
```

Pass a tool name to `run.py` to update just its results. The graphs use the
median wall time from the JSON files in `target/benchmarks`. Each command gets
one untimed validation run, then 11 runs (three for gdtoolkit).

For a quick comparison on small files, use
`python -B scripts/benchmarks/run.py --fixtures`. This uses 337 of the
[gdtoolkit fixtures](../../tests/fixtures/gdtoolkit) in this repository
(8,161 lines). Like [gdck](https://github.com/eth0net/gdck/blob/4fe3343828b13bf213941c7ec8345269b7b89f29/tools/benchmark.py),
we use scripts the tools can parse. We also require the formatters to pass
their safety checks. Results go in `target/benchmarks/fixtures` and don't
affect the graphs.

Each run uses one process. gdtoolkit and gdck run serially. For Nagg and
gdstyle we set `RAYON_NUM_THREADS` to 1, 4 or 8.

Each process reads the same unmodified scripts, including `addons`. No tool
caches file results. gdtoolkit reuses its compiled grammar. The other linters
use their default rules, while Nagg runs with all rules on to match gdtoolkit.
Output formats differ too: Nagg shows the code of all 7,560 problems, which
takes 60 of its 196 ms on one thread. The formatters check
without writing, with their default safety checks. How many scripts need
reformatting depends on the tool. gdstyle also applies lint fixes when
formatting.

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
