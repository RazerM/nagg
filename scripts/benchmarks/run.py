"""Time complete CLI runs. Run setup.py and build Nagg in release mode first."""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from contextlib import chdir
from pathlib import Path

from setup import CORPUS, WORK, copy_fixtures, verify

# gdtoolkit and gdck are serial. Both Rayon tools use the same thread counts.
THREADS = (1, 4, 8)
TOOLS = {
    "gdtoolkit": ("gdlint", "gdformat --check"),
    "gdck": ("gdck lint", "gdck format"),
    "gdstyle": ("gdstyle check", "gdstyle fmt --check"),
    "nagg": ("nagg check", "nagg format --check"),
}


def warmup(command, count):
    # A parse error and a lint finding both exit with 1. In GitLab mode only
    # read and parse errors go to stderr.
    arguments = command.split()
    if command == "gdlint":
        arguments.extend(["--format", "gitlab"])
    elif command == "nagg check":
        arguments.extend(["--output-format", "gitlab"])
    run = subprocess.run(
        [*arguments, "corpus"], capture_output=True, text=True, check=False
    )
    if run.returncode not in (0, 1):
        sys.exit(run.stderr or run.stdout)
    if command in ("gdlint", "nagg check") and run.stderr:
        sys.exit(run.stderr)
    if command == "nagg format --check":
        *messages, summary = run.stdout.splitlines() or [""]
        counts = re.fullmatch(
            r"(\d+) files would be reformatted, (\d+) files already formatted",
            summary,
        )
        if run.stderr or not counts or sum(map(int, counts.groups())) != count:
            sys.exit(run.stderr or run.stdout)
        for line in messages:
            if not line.startswith("Would reformat: "):
                sys.exit(line)
    if command == "gdformat --check":
        messages = run.stderr.splitlines()
        counts = re.fullmatch(
            r"(\d+) files would be reformatted, (\d+) files would be left unchanged\.",
            messages[-1] if messages else "",
        )
        if not counts or sum(map(int, counts.groups())) != count:
            sys.exit(run.stderr or run.stdout)
        for line in messages[:-1]:
            if not line.startswith("would reformat "):
                sys.exit(line)
    if command == "gdstyle check" and f"{count} files checked," not in run.stdout:
        sys.exit("gdstyle didn't check the whole corpus")
    return run.returncode


def measure(tool, threads, count, results_dir):
    os.environ["RAYON_NUM_THREADS"] = str(threads)
    output = results_dir / f"{tool}-{threads}.json"
    runs = 3 if tool == "gdtoolkit" else 11
    commands = TOOLS[tool]
    print(f"Timing {tool} with RAYON_NUM_THREADS={threads}", flush=True)
    expected = [warmup(command, count) for command in commands]
    subprocess.run(
        [
            "hyperfine",
            "--shell=none",
            "--ignore-failure=1",
            "--runs",
            str(runs),
            "--export-json",
            output,
            *(f"{command} corpus" for command in commands),
        ],
        check=True,
    )
    results = json.loads(output.read_text())["results"]
    for result, status in zip(results, expected, strict=True):
        if any(run["exit_code"] != status for run in result["measurements"]):
            sys.exit(f"Inconsistent exit status for {result['command']}")


def compare(tools, count, results_dir):
    for directory in (Path.cwd(), *Path.cwd().parents):
        for name in ("nagg.toml", "gdlintrc", ".gdlintrc", "gdformatrc", ".gdformatrc"):
            if (directory / name).is_file():
                sys.exit(f"{directory / name} would override the defaults")
    release = WORK.parent / "release"
    if not (release / ("nagg.exe" if os.name == "nt" else "nagg")).is_file():
        sys.exit("Run cargo build --locked --release first")
    os.environ["PATH"] = str(release) + os.pathsep + os.environ["PATH"]
    # Match gdlint, which enables all rules by default.
    Path("nagg.toml").write_text('[check]\nselect = ["ALL"]\n')
    # Include plugins, even when a tool normally skips addons/ or ignores target/.
    Path("gdstyle.toml").write_text('exclude = [".git"]\n')
    Path("gdck.toml").write_text(
        '[files]\nexclude = [".git"]\nrespect-gitignore = false\n'
    )
    for program in ("hyperfine", "nagg", "gdlint", "gdformat", "gdck", "gdstyle"):
        subprocess.run([program, "--version"], check=True)
    parsed = subprocess.run(
        ["gdck", "parse", "corpus"], capture_output=True, text=True, check=False
    )
    if parsed.returncode or f"Parsed {count} files" not in parsed.stderr:
        sys.exit(parsed.stderr or parsed.stdout)
    for tool in tools or TOOLS:
        for threads in THREADS if tool in ("nagg", "gdstyle") else (1,):
            measure(tool, threads, count, results_dir)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fixtures", action="store_true", help="use the local gdtoolkit fixtures"
    )
    parser.add_argument("tools", nargs="*", metavar="TOOL", help=", ".join(TOOLS))
    args = parser.parse_args()
    for tool in args.tools:
        if tool not in TOOLS:
            parser.error(f"unknown tool {tool!r}")
    if args.fixtures:
        results = WORK / "fixtures"
        results.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=results) as directory, chdir(directory):
            compare(args.tools, copy_fixtures(Path("corpus")), results)
    else:
        count = verify(CORPUS)
        with chdir(WORK):
            compare(args.tools, count, WORK)
