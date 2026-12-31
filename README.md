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
nagg check --statistics scripts
nagg check --output-format concise scripts
nagg check --output-format gitlab scripts > report.json
nagg format scripts
nagg format --check scripts
nagg format --diff scripts
```

`--fix` doesn't change what scripts do. Some rules have fixes that could, which
need `--fix --unsafe-fixes`. `--statistics` shows how many problems each rule has.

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

Use `--fix` to apply safe fixes. Add `--unsafe-fixes` to include fixes that
may change how a script behaves.

`--output-format concise` prints one line per problem. `--statistics` shows
counts by rule. In GitHub Actions, `--output-format github` annotates the
affected lines. Terminal output uses colour unless `NO_COLOR` is set.

Exits with 1 if there are problems, unformatted scripts or files that can't be
read, and 2 if the arguments or config are invalid.

### Rules

See the
[list of rules](https://github.com/RazerM/nagg/blob/main/docs/rules.md) for
what each rule checks, which are on by default and which `--fix` can fix.

### Configuration

Options go in a `nagg.toml` file at the root of your project. For example:

```toml
line-length = 120
exclude = ["addons"]

[check]
extend-select = ["max-returns"]
ignore = ["unused-argument"]

[check.per-file-ignores]
"tests/**" = ["function-name"]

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
# nagg: ignore[unused-argument] The engine calls it like this.
func setup(first, second, third):
	var Data = load_data()  # nagg: ignore[function-variable-name]

# nagg: disable[constant-name]
const gravity = 9.8
# nagg: enable[constant-name]

# nagg: file-ignore[function-name]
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
- [Additional rules](https://github.com/RazerM/nagg/blob/main/docs/rules.md#correctness)
  find mistakes that Godot reports when it loads a script.

See the
[full list of differences](https://github.com/RazerM/nagg/blob/main/docs/gdtoolkit.md)
for details and known gaps.

## Performance

Median wall time to lint and check formatting on 1,873 scripts (228,114 lines)
from five public Godot 4 projects. Lower is better. The scale is logarithmic.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/RazerM/nagg/main/scripts/benchmarks/dark.svg">
  <img src="https://raw.githubusercontent.com/RazerM/nagg/main/scripts/benchmarks/light.svg" alt="On eight threads, Nagg lints the scripts in 49.6 ms and checks formatting in 51 ms.">
</picture>

Measured with hyperfine 2.0.0 on eight dedicated AMD EPYC 9555P vCPUs
running Ubuntu 24.04. Each tool ran 11 times, except gdtoolkit, which ran
three times. All used their default rules and formatting checks.
[Reproduce the benchmarks](https://github.com/RazerM/nagg/tree/main/scripts/benchmarks).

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
