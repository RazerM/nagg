"""Fetch just the GDScript files, without importing or running the projects."""

import hashlib
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE.parents[1] / "target" / "benchmarks"
CORPUS = WORK / "corpus"
PROJECTS = {
    "Orama-Interactive/Pixelorama": "f6ea1d2ec4a82f9d6c6f0835140dba0f165cb7fa",
    "RodZill4/material-maker": "bc8ed144edba4229d50913ad485664b7bc40b6af",
    "godotengine/godot-demo-projects": "64e8cd6dd1495acf1dfa1461d632b9b18abeab0e",
    "dialogic-godot/dialogic": "d0f40633f25481b3dcd1871a76de850b26c10a1b",
    "MikeSchulze/gdUnit4": "264f025235efb8e77024795fb555132c32291890",
}


def verify(directory):
    digest = hashlib.sha256()
    files = sorted(directory.rglob("*.gd"), key=lambda path: path.parts)
    lines = 0
    for path in files:
        contents = path.read_bytes()
        lines += len(contents.splitlines())
        digest.update(path.relative_to(directory).as_posix().encode() + b"\0")
        digest.update(contents + b"\0")
    if (
        digest.hexdigest()
        != "8f81e0b2ba4f2801bb628696675ab8cbc3ff63948b1eeba8a9c29e9511a31dda"
    ):
        raise SystemExit(
            f"Unexpected corpus in {directory}. Move it aside and run setup.py."
        )
    print(f"{len(files):,} scripts, {lines:,} lines", flush=True)
    return len(files)


def copy_fixtures(directory):
    """Use the gdtoolkit parser and formatter fixtures all four tools accept."""
    excluded = {
        "annotation_w_semicolon_corner_case_54280.gd",
        "bare_return_in_lambdas.in.gd",
        "bare_return_in_lambdas.out.gd",
        "bug_143_comments_before_closing_bracket.in.gd",
        "bug_143_comments_before_closing_bracket.out.gd",
        "bug_326_multistatement_lambda_corner_case.out.gd",
        "bug_339_multiline_lambda.out.gd",
        "chained_comparison.gd",
        "multiline_regular_strings.gd",
        "multiline_regular_strings.in.gd",
        "multiline_regular_strings.out.gd",
        "weird_class_stmt_chain.gd",
    }
    fixtures = HERE.parents[1] / "tests" / "fixtures" / "gdtoolkit"
    for group in ("valid", "format"):
        shutil.copytree(
            fixtures / group,
            directory / group,
            ignore=shutil.ignore_patterns(*excluded),
        )
    files = list(directory.rglob("*.gd"))
    lines = sum(len(path.read_bytes().splitlines()) for path in files)
    print(f"{len(files):,} fixtures, {lines:,} lines", flush=True)
    return len(files)


def download():
    WORK.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as temporary:
        corpus = Path(temporary) / "corpus"
        for project, revision in PROJECTS.items():
            name = project.split("/")[1]
            repository = corpus / name
            subprocess.run(["git", "init", "-q", repository], check=True)
            git = ["git", "-C", repository, "-c", "core.autocrlf=false"]
            url = f"https://github.com/{project}.git"
            subprocess.run([*git, "remote", "add", "origin", url], check=True)
            subprocess.run(
                [
                    *git,
                    "fetch",
                    "-q",
                    "--depth=1",
                    "--filter=blob:none",
                    "origin",
                    revision,
                ],
                check=True,
            )
            subprocess.run(
                [*git, "sparse-checkout", "set", "--no-cone", "*.gd"], check=True
            )
            subprocess.run([*git, "checkout", "-q", "--detach", revision], check=True)
            (repository / ".git").rename(Path(temporary) / name)
        for path in (HERE / "exclude.txt").read_text().splitlines():
            (corpus / path).unlink()
        verify(corpus)
        corpus.rename(CORPUS)


if __name__ == "__main__":
    if CORPUS.exists():
        verify(CORPUS)
    else:
        download()
