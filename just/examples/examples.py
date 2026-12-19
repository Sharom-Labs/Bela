"""Run every example in examples/ with bela: the Jupyter notebooks (cell by
cell in an IPython shell, as a kernel runs them), the marimo notebooks (as
``python examples/marimo/<name>.py`` runs them), the native API notebooks in
examples/native/ (run the same way) and the demo scripts.

    uv run just/examples/examples.py                  # run everything, report failures
    uv run just/examples/examples.py density spin     # only examples with these names

The examples other than examples/native/ are generated from SymPy's upstream
examples (examples/upstream/) by ``just examples-sync`` (just/examples/examples_sync.py).

A cell raising an error is reported (some cells raise in SymPy 1.14 too;
tests/py/examples/test_examples.py compares every cell with SymPy). Runs in the
project environment (``uv run`` syncs it), one example at a time.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))





import argparse
import os
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = ROOT / "examples"
sys.path.insert(0, str(ROOT / "just"))
# Examples that raise in SymPy 1.14 as well (the tests check bela raises
# the same): reported, not counted as failures.
KNOWN = {
    "IntegrationOverPolytopes": "plot_polytope raises NotImplementedError in SymPy 1.14",
}


def jupyter_notebooks():
    return sorted((EXAMPLES / "jupyter").glob("*.ipynb"))


def marimo_notebooks():
    return sorted((EXAMPLES / "marimo").glob("*.py"))


def native_notebooks():
    return sorted((EXAMPLES / "native").glob("*.py"))


def scripts():
    return sorted((EXAMPLES / "scripts").glob("*/*.py"))


def child_env() -> dict:
    # Plots render off screen; SymPy's own output order depends on string
    # hashes in places, so examples run with the hash seed the tests use.
    return dict(os.environ, MPLBACKEND="Agg", PYTHONHASHSEED="0")


def run(kind: str, path: Path) -> tuple[bool, str]:
    """Run one example; (ok, a note on what failed)."""
    if kind == "jupyter":
        import json

        cmd = [sys.executable, str(ROOT / "just/examples/_example_runner.py"), kind, str(path)]
        p = subprocess.run(
            cmd, capture_output=True, text=True, env=child_env(), check=False,
            encoding="utf-8",
        )
        if p.returncode:
            return False, " ".join(p.stderr.strip().splitlines()[-1:])
        errors = [
            f"cell {i}: {c['error']['type']}"
            for i, c in enumerate(json.loads(p.stdout))
            if c["error"]
        ]
        return not errors, ", ".join(errors)
    cmd = [sys.executable, str(path)]
    p = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        env=child_env(),
        cwd=path.parent,
        check=False,
        encoding="utf-8",
    )
    tail = p.stderr.strip().splitlines()[-1:] if p.returncode else ""
    return p.returncode == 0, " ".join(tail)


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("names", nargs="*", help="only examples with these names")
    args = parser.parse_args()
    todo = [
        *(("jupyter", p) for p in jupyter_notebooks()),
        *(("marimo", p) for p in marimo_notebooks()),
        *(("native", p) for p in native_notebooks()),
        *(("script", p) for p in scripts()),
    ]
    if args.names:
        todo = [(k, p) for k, p in todo if p.stem in args.names]
    failed = 0
    for kind, path in todo:
        start = time.perf_counter()
        ok, note = run(kind, path)
        known = not ok and path.stem in KNOWN
        failed += not ok and not known
        status = "ok  " if ok else "known" if known else "FAIL"
        note = f"{note} ({KNOWN[path.stem]})" if known else note
        rel = path.relative_to(ROOT)
        print(f"{status:5} {kind:8} {rel} ({time.perf_counter() - start:.1f} s) {note}")
    print(f"{len(todo) - failed} of {len(todo)} examples ran as expected")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
