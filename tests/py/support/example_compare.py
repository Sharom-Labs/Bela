"""Shared by tests/py/examples/test_examples*.py: run an example from examples/ in a
fresh child (just/examples/_example_runner.py) with bela or with SymPy (the same
source, its ``sympy_bela`` imports importing ``sympy``) and compare the records.

SymPy's record is a cached reference (tests/py/support/reference_cache.py), keyed by
the example's source and the runner's; bela always runs live. Children run
with ``PYTHONHASHSEED=0``: SymPy's own output depends on string hashes in
places (the coupled-cluster script's dummy-index choices), and bela gives
SymPy's answer for that seed.
"""

from __future__ import annotations

import functools
import hashlib
import json
import os
import subprocess
import sys
from importlib.metadata import version
from pathlib import Path

from relational_display import normalize_relational_display

ROOT = Path(__file__).resolve().parents[3]
EXAMPLES = ROOT / "examples"
RUNNER = ROOT / "just" / "examples/_example_runner.py"
# A cell running longer than this is hung (it records CellTimeout).
CELL_TIMEOUT = "300"

JUPYTER = sorted((EXAMPLES / "jupyter").glob("*.ipynb"))
MARIMO = sorted((EXAMPLES / "marimo").glob("*.py"))
SCRIPTS = sorted((EXAMPLES / "scripts").glob("*/*.py"))


# This pytest session's directory for results its workers share (conftest
# sets it), else None: the session computes each shared result once, in
# whichever worker needs it first (bela still runs every time: never
# across sessions).
SESSION: Path | None = None


def session_shared(name: str, compute):
    """``compute()`` (a JSON value) once per pytest session, not once per
    worker: test_examples.py and test_examples_marimo.py run in different
    workers and each needed the same generated files and bela records."""
    if SESSION is None:
        return compute()
    from reference_cache import atomic_json, locked

    path = SESSION / f"{hashlib.sha256(name.encode()).hexdigest()}.json"
    with locked(path.with_suffix(".lock")):
        if path.exists():
            return json.loads(path.read_text(encoding="utf-8"))
        value = compute()
        atomic_json(path, value)
        return value


@functools.cache
def generated() -> tuple[dict, tuple]:
    """What just/examples/_example_generate.py makes from examples/upstream/ and
    examples/patches.toml: ({path relative to examples/: text}, problems).
    Generated in a child process: generating imports bela modules (to
    expand star imports), which must not leak into this worker's tests."""
    code = (
        "import json, sys; sys.path.insert(0, sys.argv[1]); "
        "import _example_generate as g; print(json.dumps(g.generate()))"
    )

    def generate():
        p = subprocess.run(
            [sys.executable, "-c", code, str(ROOT / "just" / "examples")],
            capture_output=True,
            text=True,
            encoding="utf-8",
            cwd=ROOT,
            check=False,
        )
        if p.returncode:
            raise RuntimeError(f"generating the examples failed:\n{p.stderr[-4000:]}")
        return json.loads(p.stdout)

    files, problems = session_shared("generated examples", generate)
    return files, tuple(problems)


def ids(paths):
    return [str(p.relative_to(EXAMPLES)) for p in paths]


def run_example(kind: str, path: Path, engine: str) -> list:
    env = dict(
        os.environ,
        PYTHONHASHSEED="0",
        MPLBACKEND="Agg",
        EXAMPLE_CELL_TIMEOUT=CELL_TIMEOUT,
    )
    p = subprocess.run(
        [sys.executable, str(RUNNER), kind, str(path), "--engine", engine],
        capture_output=True,
        text=True,
        env=env,
        cwd=ROOT,
        check=False,
    )
    if p.returncode:
        raise RuntimeError(f"{engine} run of {path.name} crashed:\n{p.stderr[-4000:]}")
    return json.loads(p.stdout)


@functools.cache
def bela_record(kind: str, path: Path) -> list:
    return session_shared(
        f"sympy_bela record {kind} {path.resolve()}",
        lambda: run_example(kind, path, "sympy_bela"),
    )


# Output lines SymPy itself prints differently from run to run (in the same
# process state and hash seed): the line after the given one is not compared.
VARYING = {
    # substitute_dummies picks different (equivalent) dummy indices.
    "scripts/intermediate/coupled_cluster.py": "CC T2:",
}


def without_varying(path: Path, record: list) -> list:
    marker = VARYING.get(str(path.relative_to(EXAMPLES)).replace("\\", "/"))
    if marker is None:
        return record
    for cell in record:
        for event in cell["events"]:
            if event[0] == "stdout":
                lines = event[1].split("\n")
                for i, line in enumerate(lines[:-1]):
                    if line == marker:
                        lines[i + 1] = "<varies in SymPy>"
                event[1] = "\n".join(lines)
    return record


# These two cold references dominate the notebook comparison time. Only
# the reviewable reference is stored; the entire bela notebook runs live.
STORED_JUPYTER = {
    "jupyter/limit_examples_advanced.ipynb",
    "jupyter/plot_advanced.ipynb",
}


def sympy_record(cache, kind: str, path: Path, stored=None) -> list:
    relative = path.relative_to(EXAMPLES)
    source_digest = hashlib.sha256(path.read_bytes()).hexdigest()
    runner_digest = hashlib.sha256(RUNNER.read_bytes()).hexdigest()
    if (
        kind == "jupyter"
        and relative.as_posix() in STORED_JUPYTER
        and stored is not None
    ):
        return stored(
            "IPython cell records from the pinned SymPy example runner",
            {
                "notebook": relative.as_posix(),
                "source_sha256": source_digest,
                "runner_sha256": runner_digest,
                "cell_timeout": CELL_TIMEOUT,
                "child_hash_seed": 0,
                "backend": "Agg",
                "dependencies": {
                    name: version(name)
                    for name in ("ipython", "matplotlib", "nbformat", "numpy")
                },
            },
            lambda: run_example(kind, path, "sympy"),
        )
    if (
        kind == "marimo"
        and relative.as_posix() == "marimo/plot_advanced.py"
        and stored is not None
    ):
        return stored(
            "marimo cell records from the pinned SymPy example runner",
            {
                "notebook": relative.as_posix(),
                "source_sha256": source_digest,
                "runner_sha256": runner_digest,
                "cell_timeout": CELL_TIMEOUT,
                "child_hash_seed": 0,
                "backend": "Agg",
                "dependencies": {
                    name: version(name)
                    for name in ("marimo", "matplotlib", "numpy", "scipy")
                },
            },
            lambda: run_example(kind, path, "sympy"),
        )
    if (
        kind == "script"
        and stored is not None
        and relative.as_posix()
        in {
            "scripts/intermediate/coupled_cluster.py",
            "scripts/advanced/curvilinear_coordinates.py",
        }
    ):
        return stored(
            "script records from the pinned SymPy example runner",
            {
                "script": relative.as_posix(),
                "source_sha256": source_digest,
                "runner_sha256": runner_digest,
                "cell_timeout": CELL_TIMEOUT,
                "child_hash_seed": 0,
                "varying_line_marker": VARYING.get(relative.as_posix()),
            },
            lambda: without_varying(path, run_example(kind, path, "sympy")),
        )
    case = ["examples", kind, str(relative), source_digest, runner_digest]

    def compute():
        record = without_varying(path, run_example(kind, path, "sympy"))
        return json.dumps(record, sort_keys=True)

    return json.loads(cache.expected(case, compute))


# List only parts of a cell that cannot yet match the reference.
KNOWN_DIFFERENCES = {}


def known_differences(path: Path) -> dict:
    return KNOWN_DIFFERENCES.get(path.relative_to(EXAMPLES).as_posix(), {})


def _plot_reference_display(value):
    # Keep rich display payloads (LaTeX, images), source and diagnostics
    # exact. Only the text views of this reviewed example embed #514 math.
    if isinstance(value, dict):
        return {
            key: normalize_relational_display(item)
            if key in {"repr", "str", "text/plain"}
            else _plot_reference_display(item)
            for key, item in value.items()
        }
    if isinstance(value, list):
        return [_plot_reference_display(item) for item in value]
    return value


def assert_same(kind: str, path: Path, cache, *, stored=None) -> None:
    """Every cell's record (output, displays, warnings, error) is SymPy's,
    except the parts ``KNOWN_DIFFERENCES`` lists, which must differ."""
    ours = without_varying(path, json.loads(json.dumps(bela_record(kind, path))))
    theirs = sympy_record(cache, kind, path, stored)
    if kind == "script" and path.relative_to(EXAMPLES).as_posix() == (
        "scripts/advanced/relativity.py"
    ):
        # The native solver's parameterization agrees with the entire
        # pinned-master record. Check the current script against both complete
        # records; neither comparison drops any part of stdout.
        adoption = json.loads(
            (ROOT / "tests/py/examples/data/relativity_master_record.json").read_text()
        )
        assert (
            hashlib.sha256(path.read_bytes()).hexdigest() == adoption["source_sha256"]
        )
        assert theirs == adoption["sympy_1_14"]
        theirs = adoption["master"]
    assert len(ours) == len(theirs)
    for cell, key in known_differences(path):
        assert ours[cell].get(key) != theirs[cell].get(key), (
            f"cell {cell}'s {key} now matches SymPy: drop it from KNOWN_DIFFERENCES"
        )
        ours[cell][key] = theirs[cell][key]
    if path.relative_to(EXAMPLES).as_posix() in {
        "jupyter/plot_advanced.ipynb",
        "marimo/plot_advanced.py",
    }:
        theirs = [
            expected if actual == expected else _plot_reference_display(expected)
            for actual, expected in zip(ours, theirs, strict=True)
        ]
    differing = [i for i, (a, b) in enumerate(zip(ours, theirs)) if a != b]
    if differing:
        i = differing[0]
        report = {
            key: {"sympy_bela": ours[i].get(key), "sympy": theirs[i].get(key)}
            for key in sorted(set(ours[i]) | set(theirs[i]))
            if ours[i].get(key) != theirs[i].get(key)
        }
        raise AssertionError(
            f"cells {differing} differ; first, cell {i}:\n"
            + json.dumps(report, indent=1, ensure_ascii=False)[:6000]
        )
