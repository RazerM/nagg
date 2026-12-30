<p>
  <a href="https://pypi.org/project/nagg/"><img src="https://img.shields.io/pypi/v/nagg.svg" alt="PyPI" /></a>
  <a href="https://raw.githubusercontent.com/RazerM/nagg/main/LICENSE"><img src="https://img.shields.io/pypi/l/nagg.svg" alt="MIT License" /></a>
</p>

# Nagg

> _Fail again. Fail better._
>
> — Samuel Beckett, _Worstward Ho_ (1983)

A fast linter and formatter for GDScript, the language of the
[Godot](https://godotengine.org) game engine. It ships as a single executable
with no dependencies and follows Godot 4.8 syntax.

```sh
nagg check .         # find problems
nagg check --fix .   # fix problems where possible
nagg format .        # format scripts
```

Nagg started as a Rust port of `gdlint` and `gdformat` from
[gdtoolkit](https://github.com/Scony/godot-gdscript-toolkit) and can replace
both.

## Usage

```sh
uv tool install nagg
```

Or build from source with Cargo:

```sh
cargo install --locked --git https://github.com/RazerM/nagg nagg
```

Both commands take scripts and directories, and use the current directory by
default.

```sh
nagg check scripts
nagg check --output-format concise scripts
nagg check --output-format gitlab scripts > report.json
nagg format scripts
nagg format --check scripts
nagg format --diff scripts
```

`nagg check` shows the code for each problem, and marks the ones that `--fix` can
fix with `[*]`:

```text
class-variable-name: Class-scope variable name `Health` is not valid
 --> scripts/player.gd:3:5
  |
1 | extends Node
2 |
3 | var Health := 3
  |     ^^^^^^

Found 1 problem.
```

With `--output-format concise`, each problem is on one line. The output has
colours in a terminal, unless `NO_COLOR` is set.

Exits with 1 if there are problems, unformatted scripts or files that can't be
read, and 2 if the arguments or config are invalid.

### Rules

All rules are on by default. See the
[list of rules](https://github.com/RazerM/nagg/blob/main/docs/rules.md) for
what each one checks and which ones `--fix` can fix.

### Configuration

Options go in a `nagg.toml` file at the root of your project. For example:

```toml
line-length = 120
exclude = ["addons"]

[check]
disable = ["max-returns"]

[format]
indent-style = "space"
```

See the
[list of options](https://github.com/RazerM/nagg/blob/main/docs/configuration.md)
for all options and defaults. Without a `nagg.toml`, Nagg reads gdtoolkit's
`gdlintrc` and `gdformatrc` files.

### Comments

Comments turn off rules for a part of a script:

```gdscript
# nagg: ignore[function-arguments-number] The engine calls it like this.
func setup(first, second, third):
	var Data = load_data()  # nagg: ignore[function-variable-name]

# nagg: disable[max-line-length]
const LONG = "..."
# nagg: enable[max-line-length]

# nagg: file-ignore[max-public-methods]
```

See [comments](https://github.com/RazerM/nagg/blob/main/docs/comments.md)
for details, including `# nagg: ignore[format]`. gdtoolkit's `# gdlint:` and
`# gdformat:` comments still work.

### Hooks

To use the hooks in [prek](https://github.com/j178/prek) or pre-commit:

```yaml
- repo: https://github.com/RazerM/nagg-pre-commit
  rev: 0.1.0
  hooks:
    - id: nagg-check
      args: [--fix]
    - id: nagg-format
```

## Differences from gdtoolkit

- Multiline lambdas inside brackets are formatted in a way that Godot accepts.
- Comments stay with the code they are next to.
- The parser follows Godot, so it accepts valid scripts that gdtoolkit can't
  parse.
- [Additional rules](https://github.com/RazerM/nagg/blob/main/docs/rules.md#errors)
  find mistakes that Godot reports when it loads a script.

See the
[full list of differences](https://github.com/RazerM/nagg/blob/main/docs/gdtoolkit.md)
for details and known gaps.

## Performance

Wall time over a private Godot 4.8 project with 1,669 scripts and 652,560
lines, on an Apple M1 Max with 10 cores:

| Command                                   | gdtoolkit 4.8.0, 1 process | gdtoolkit 4.8.0, 4 processes | Nagg, 1 thread | Nagg, 4 threads |
| ----------------------------------------- | -------------------------: | ---------------------------: | -------------: | --------------: |
| `gdlint`, `nagg check`                    |                    129.7 s |                       28.9 s |          0.6 s |           0.2 s |
| `gdformat --check`, `nagg format --check` |                    103.7 s |                       31.9 s |          0.6 s |           0.2 s |

The gdtoolkit times are from a single run; the Nagg times are the median of
three runs. Nearly all of the scripts were already formatted. Rewriting 1,553
unformatted scripts from the same project takes 0.6 s on four threads.

## Development

| Crate              | Contents                                    |
| ------------------ | ------------------------------------------- |
| `nagg_source_file` | Source text, line endings and line numbers  |
| `nagg_ast`         | Tokens, syntax tree and visitor             |
| `nagg_parser`      | Lexer and parser                            |
| `nagg_linter`      | Lint rules                                  |
| `nagg_formatter`   | Formatter                                   |
| `nagg_suppression` | Comments that turn off rules and formatting |
| `nagg`             | The command line interface                  |

```sh
cargo test
cargo clippy --all-targets
cargo fmt
```

Many tests are snapshots. Review changes to them with `cargo insta review`. The
fixtures in `tests/fixtures/gdtoolkit` come from gdtoolkit's test suite.

## Origins

Nagg is a new implementation, but much of what it does was worked out by
others:

- [gdtoolkit](https://github.com/Scony/godot-gdscript-toolkit) by Pawel Lampe
  and contributors (v4.8.0): the lint rules (names and defaults) outside the
  additional ones, the formatting style, config files, comments, many command
  line options and the fixtures in `tests/fixtures/gdtoolkit`.
- [Godot Engine](https://github.com/godotengine/godot) by its contributors: the
  tokenizer and parser (ported from Godot 4.8), and the checks behind the
  additional rules.
- [Ruff](https://github.com/astral-sh/ruff) by Astral: the architecture of the
  workspace, parser, linter and formatter, and the layout of the output.

Nagg isn't affiliated with any of these projects.

## License

MIT. [LICENSE](https://github.com/RazerM/nagg/blob/main/LICENSE) has the copyright notices and licenses of all three
projects as well.
