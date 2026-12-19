"""Correctness half of just/coverage/conformance.py: run the existing tools and
reduce their output to {module: [passed, total]}.

- tests:    bench/sympy_suite.py --all --list-passing, against every
            ``def test_*`` in the installed SymPy's test files (minus
            testing/ and external/, like sympy_suite.all_test_files)
- doctests: just/reference/sympy_doctests.py, relative to its --reference run
- api:      just/coverage/api_surface.py --json, conforming names per module
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os
import re
import subprocess

from just.coverage._api_surface_summary import tally
from just.coverage._conformance_speed import PY, ROOT, module_of
from just.reference._sympy_doctest_report import compare

OUT = ROOT / "target" / "conformance"
TEST_DEF = re.compile(r"^def (test_\w+)", re.MULTILINE)
DOCTEST_REFERENCE = ROOT / "target" / "sympy_doctests" / "reference.json"


def child_env() -> dict:
    env = dict(os.environ)
    env.pop("VIRTUAL_ENV", None)  # children use the project's own venv
    return env


def run_logged(cmd: list[str], log: Path) -> str:
    """Run a tool, keeping its stdout in ``log``; stderr passes through."""
    print(f"conformance: {' '.join(cmd)}", file=sys.stderr, flush=True)
    log.parent.mkdir(parents=True, exist_ok=True)
    p = subprocess.run(
        cmd,
        cwd=ROOT,
        env=child_env(),
        stdout=subprocess.PIPE,
        text=True,
        check=False,
        encoding="utf-8",
    )
    log.write_text(p.stdout, encoding="utf-8")
    if p.returncode:
        sys.exit(f"conformance: {cmd[0:4]} failed (exit {p.returncode}); see {log}")
    return p.stdout


def sympy_root() -> Path:
    out = subprocess.run(
        [str(PY), "-c", "import sympy, os; print(os.path.dirname(sympy.__file__))"],
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return Path(out.stdout.strip())


def sympy_version() -> str:
    out = subprocess.run(
        [str(PY), "-c", "import sympy; print(sympy.__version__)"],
        capture_output=True,
        text=True,
        check=False,
        encoding="utf-8",
    )
    return out.stdout.strip() or "?"


def defined_tests(root: Path) -> dict[str, set[str]]:
    """{file: test names} for SymPy's test files, as the suite collects them."""
    tests = {}
    for path in sorted(root.rglob("tests/test_*.py")):
        rel = path.relative_to(root).as_posix()
        if not rel.startswith(("testing/", "external/")):
            tests[rel] = set(TEST_DEF.findall(path.read_text(encoding="utf-8")))
    return tests


def tests_by_module(passing: list[str], defined: dict[str, set[str]]) -> dict:
    """{module: [passing, total]}; a passing name must be a defined test."""
    out: dict[str, list[int]] = {}
    for rel, names in defined.items():
        out.setdefault(module_of(rel), [0, 0])[1] += len(names)
    for line in set(passing):
        rel, _, name = line.partition("::")
        if name in defined.get(rel, ()):
            out[module_of(rel)][0] += 1
    return dict(sorted(out.items()))


def measure_tests(reuse: bool, guard: bool) -> dict:
    saved = OUT / "tests_passing.txt"
    if guard:
        source = ROOT / "tests" / "py" / "sympy_suite_passing.txt"
        passing = source.read_text(encoding="utf-8").split()
    elif reuse and saved.exists():
        passing = saved.read_text(encoding="utf-8").split()
    else:
        cmd = ["uv", "run", "--no-sync", "python", "bench/sympy_suite.py", "--all"]
        out = run_logged([*cmd, "--list-passing"], saved)
        passing = [line for line in out.split() if "::" in line]
    return tests_by_module(passing, defined_tests(sympy_root()))


def doctests_by_module(result: dict, reference: dict) -> dict:
    rel = compare(result, reference) or {"by_module": {}}
    return {
        m: [r.get("docstrings", 0), r.get("ref_docstrings", 0)]
        for m, r in sorted(rel["by_module"].items())
    }


def measure_doctests(reuse: bool) -> dict:
    saved = OUT / "doctests.json"
    script = ["uv", "run", "just/reference/sympy_doctests.py"]
    if not DOCTEST_REFERENCE.exists():
        run_logged([*script, "--reference"], OUT / "doctests-reference.log")
    if not (reuse and saved.exists()):
        run_logged([*script, "--json", str(saved)], OUT / "doctests.log")
    result = json.loads(saved.read_text(encoding="utf-8"))
    reference = json.loads(DOCTEST_REFERENCE.read_text(encoding="utf-8"))
    return doctests_by_module(result, reference)


def api_by_module(data: dict) -> dict:
    groups, _ = tally(data["modules"])
    return {m: [c["names"] - c["gaps"], c["names"]] for m, c in sorted(groups.items())}


def measure_api(reuse: bool) -> dict:
    saved = OUT / "api.json"
    if not (reuse and saved.exists()):
        run_logged(
            ["uv", "run", "just/coverage/api_surface.py", "--json", str(saved)],
            OUT / "api.log",
        )
    return api_by_module(json.loads(saved.read_text(encoding="utf-8")))
