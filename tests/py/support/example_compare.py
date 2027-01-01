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
import re
import subprocess
import sys
from importlib.metadata import version
from pathlib import Path

from pristine_python import PristinePython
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


# What an example of each kind imports besides bela. Importing these takes
# most of a small example's time: bela's examples run in forks of a process
# that has done it once, each still in a process of its own.
IMPORTS = {
    "jupyter": ("IPython", "nbformat", "matplotlib.pyplot"),
    "marimo": ("marimo", "matplotlib.pyplot"),
    "script": ("matplotlib.pyplot",),
}
# The first import of bela chooses between Unicode and ASCII output by the
# stdout it finds. An example imports it while the runner records, and that
# stdout has no encoding: ASCII. A fork has the choice of the earlier import.
RUN_FORKED = """
import runpy, sys
from sympy_bela.sympy.printing.pretty.pretty_symbology import pretty_use_unicode
pretty_use_unicode(False)
sys.argv.pop(0)
runpy.run_path(sys.argv[0], run_name="__main__")
"""


@functools.cache
def _runner(kind: str) -> PristinePython:
    return PristinePython("0", preload_bela=True, modules=IMPORTS[kind])


def close_runners() -> None:
    for kind in IMPORTS:
        _runner(kind).close()
    _runner.cache_clear()


def run_example(kind: str, path: Path, engine: str) -> list:
    env = dict(
        os.environ,
        PYTHONHASHSEED="0",
        PYTHONUTF8="1",
        MPLBACKEND="Agg",
        EXAMPLE_CELL_TIMEOUT=CELL_TIMEOUT,
    )
    args = [kind, str(path), "--engine", engine]
    if engine == "sympy_bela":
        p = _runner(kind).run(
            RUN_FORKED, [str(RUNNER), *args], timeout=None, cwd=ROOT, env=env
        )
    else:
        p = subprocess.run(
            [sys.executable, str(RUNNER), *args],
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


# Parts of a record that rightly differ from SymPy's: {example: {where: what
# bela gives there}}, `where` being the keys and indexes that lead to it in the
# record. Everything else in the cell is still compared.
_ATAN = "atan(x/sqrt(y))/sqrt(y)"  # its derivative is 1/(x**2 + y)
# The solutions also where a = 0 or b = 0
# (docs/known-differences/affine-solve-divides-by-a-vanishing-parameter.md).
_QUADRATIC = (
    "Union(ConditionSet(x, Eq(a, 0) & Ne(b, 0), {-c/b}), "
    "ConditionSet(x, Eq(a, 0) & Eq(b, 0) & Eq(c, 0), Complexes), "
    "ConditionSet(x, Ne(a, 0), {-b/(2*a) - sqrt(-4*a*c + b**2)/(2*a), "
    "-b/(2*a) + sqrt(-4*a*c + b**2)/(2*a)}))"
)


def _value(text: str) -> dict:
    return {"repr": text, "str": text}


KNOWN_DIFFERENCES = {
    # `simplify` gives other forms of some entries of the inverse metrics, with
    # the same values.
    "scripts/advanced/curvilinear_coordinates.py": {(0, "events"): ...},
    "jupyter/sympy_in_10_minutes.ipynb": {
        (20, "result"): _value(_ATAN),
        (20, "shown"): ...,  # the same value, typeset
        (23, "events"): ...,  # `integrate??`: SymPy's is a Python function
        (24, "result"): _value(_QUADRATIC),
        (24, "shown"): ...,
        (25, "result"): _value(_QUADRATIC),
        (25, "shown"): ...,
    },
    "marimo/sympy_in_10_minutes.py": {
        (0, "outputs", 30): _value(_ATAN),
        (0, "outputs", 38): _value(_QUADRATIC),
        (0, "outputs", 40): _value(_QUADRATIC),
    },
}


def known_differences(path: Path) -> dict:
    return KNOWN_DIFFERENCES.get(path.relative_to(EXAMPLES).as_posix(), {})


# What `help` and `init_session` say about the package itself.
_ABOUT_THE_PACKAGE = [
    (
        re.compile(
            r"Help on (?:built-in )?function (\w+) in module "
            r"(?:sympy_bela\._sympy_bela|sympy_bela|sympy)\."
        ),
        r"Help on function \1 in module sympy.",
    ),
    (
        re.compile(r"console for SymPy \S+ (\(Python \S+\)) \(ground types: \w+\)"),
        r"console for SymPy \1",
    ),
    (
        re.compile(r"(?m)^>>> from sympy_bela\.sympy import \*$"),
        ">>> from sympy import *",
    ),
    (re.compile(r"https://docs\.sympy\.org/[\w.]+/"), "https://docs.sympy.org/"),
]


def _without_package(record: list) -> list:
    for cell in record:
        for event in cell["events"]:
            if event[0] == "stdout":
                for pattern, text in _ABOUT_THE_PACKAGE:
                    event[1] = pattern.sub(text, event[1])
    return record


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
    ours, theirs = _without_package(ours), _without_package(theirs)
    for (*to, key), known in known_differences(path).items():
        mine, reference = ours, theirs
        for step in to:
            mine, reference = mine[step], reference[step]
        where = f"{path.name}, {[*to, key]}"
        assert mine[key] != reference[key], (
            f"{where} now matches SymPy: drop it from KNOWN_DIFFERENCES"
        )
        assert known in (..., mine[key]), f"{where} is neither SymPy's nor the known"
        mine[key] = reference[key]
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
