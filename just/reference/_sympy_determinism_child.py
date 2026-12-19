"""Child process of just/reference/sympy_determinism.py: one unit under one variant.

Runs in an environment with real SymPy (the project's, or another one given
with ``--python``, e.g. SymPy master); bela is never imported. The hash
seed is set by the parent (PYTHONHASHSEED); the rest of the variant is
applied here, in-process:

- ``dummy``: the global Dummy counter is advanced by this many before each
  test (doctests: before the module's examples);
- ``warm``: the cache is not cleared between tests/cases and an unrelated
  warm-up workload runs first, so cached results are present;
- ``rng``: the seed of SymPy's random generator (``sympy.core.random``) and
  of the ``random`` module.

    python just/reference/_sympy_determinism_child.py --kind test --unit core/tests/test_basic.py \\
        --variant '{"dummy": 99, "warm": true, "rng": 1}' --out F.json

Kinds: ``doctest`` (unit: a dotted module; outcome per example, with the
output on a mismatch), ``test`` (unit: a test file under the sympy package;
status per test function) and ``fuzz`` (unit: a JSON-lines file of
differential-fuzzer cases; SymPy's outcome per case). The result is one JSON
object ``{"results": {key: outcome}, "seconds": ...}`` written to ``--out``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import re
import signal
import time

from just.runtime.workspace_tmp import workspace_tempdir

HERE = Path(__file__).resolve().parents[2] / "just"
ROOT = HERE.parent

# Unrelated everyday work whose results land in SymPy's caches.
WARMUP = """
from sympy import *
x, y, z, t = symbols('x y z t')
n = Symbol('n', integer=True)
expand((x + y + 1)**6)
factor(x**6 - y**6)
simplify(sin(x)**2 + cos(x)**2 + exp(x)*exp(y))
integrate(x*sin(x) + exp(2*x)*cos(x), x)
solve(x**3 - 2*x + 1, x)
limit(sin(x)/x, x, 0)
series(exp(x)*cos(x), x, 0, 6)
summation(1/n**2, (n, 1, oo))
Matrix([[x, 1], [2, y]]).det()
apart(1/((x + 1)*(x - 2)), x)
nsimplify(sqrt(2) + 0.5)
dsolve(Derivative(Function('f')(t), t, 2) + Function('f')(t), Function('f')(t))
"""


class Timeout(BaseException):
    """The per-item alarm (not an ``Exception``: code under test catching
    ``Exception`` must not swallow it)."""


def _alarm(*_):
    raise Timeout


class State:
    """The variant's history-dependent state, reapplied before each item."""

    def __init__(self, variant: dict):
        from sympy import Dummy

        self.variant = variant
        self.dummy0 = Dummy._count
        self.warmed = False

    def reset(self, name: str = "") -> None:
        import random

        from sympy import Dummy
        from sympy.core import random as srandom
        from sympy.core.cache import clear_cache

        v = self.variant
        if v.get("warm"):
            if not self.warmed:
                exec(WARMUP, {})  # noqa: S102
                self.warmed = True
        else:
            clear_cache()
        Dummy._count = self.dummy0 + int(v.get("dummy", 0))
        seed = int(v.get("rng", 0))
        srandom.seed(seed)
        random.seed(seed)


def run_tests(unit: str, variant: dict, timeout: int) -> dict:
    """Each test function of SymPy test file ``unit`` (relative to the sympy
    package), in definition order, as bench/sympy_suite.py runs them but
    against SymPy itself."""
    import importlib
    import traceback

    import sympy
    import sympy.testing.pytest as sympy_pytest

    sys.path.insert(0, str(ROOT / "bench"))
    from sympy_suite import run_test, select_tests

    file = Path(sympy.__file__).parent / unit
    results: dict[str, str] = {}
    if "hypothesis" in file.read_text(encoding="utf-8"):
        # SymPy's conftest profile: no deadline, otherwise Hypothesis defaults
        # (random examples, health checks), as SymPy's CI runs them.
        import hypothesis

        hypothesis.settings.register_profile("sympy", deadline=None)
        hypothesis.settings.load_profile("sympy")
    try:
        mod = importlib.import_module(
            ".".join(("sympy", *Path(unit).with_suffix("").parts))
        )
    except BaseException as e:  # noqa: BLE001
        return {"<import>": f"error: {type(e).__name__}: {e}"[:300]}
    state = State(variant)
    selected, _ = select_tests(mod, None)
    for name, fn in selected.items():
        if getattr(mod, "disabled", False):
            results[name] = "skip"
            continue
        if getattr(fn, "_slow", False):
            results[name] = "skip(slow)"
            continue
        state.reset(name)
        if hasattr(signal, "SIGALRM"):
            signal.alarm(timeout)
        try:
            run_test(fn, sympy_pytest)
            results[name] = "pass"
        except sympy_pytest.XFail:
            results[name] = "xfail"
        except sympy_pytest.Skipped:
            results[name] = "skip"
        except Timeout:
            results[name] = "timeout"
        except BaseException as e:
            if isinstance(e, KeyboardInterrupt):
                raise
            kind = type(e).__name__
            if kind == "Skipped":
                results[name] = "skip"
            elif kind == "XPass":
                results[name] = "xpass"
            else:
                where = ""
                for fr in traceback.extract_tb(e.__traceback__):
                    if fr.filename == str(file):
                        where = f" [line {fr.lineno}]"
                try:
                    msg = str(e)
                except Exception:  # noqa: BLE001
                    msg = ""
                results[name] = f"fail: {kind}: {msg}"[:300] + where
        finally:
            if hasattr(signal, "SIGALRM"):
                signal.alarm(0)
    return results


def run_doctests(unit: str, variant: dict, timeout: int) -> dict:
    """The docstring examples of module ``unit``, through the doctest
    child's SymPy-reference mode; the outcome of each example is its status
    plus, on a mismatch, the output it printed."""
    sys.path.insert(0, str(HERE))
    from just.reference import _sympy_doctest_child as dc

    with workspace_tempdir("sympy-determinism-") as d:
        out = Path(d) / "out.jsonl"
        holder = {}

        def prepare():
            holder["state"] = State(variant)
            holder["state"].reset()

        dc.run_modules([unit], "reference", [str(out)], timeout, prepare=prepare)
        results: dict[str, str] = {}
        for line in out.read_text(encoding="utf-8").splitlines():
            rec = json.loads(line)
            if rec["type"] == "example":
                key = f"{rec['name']}#{rec['index']}"
                results[key] = (
                    rec["outcome"]
                    if rec["outcome"] == "pass"
                    else f"{rec['outcome']}: {rec.get('got', '')}"
                )
            elif rec["type"] == "module":
                results["<import>"] = "error: " + rec["error"][:300]
    return results


def run_fuzz(unit: str, variant: dict, timeout: int) -> dict:
    """SymPy's outcome on each differential-fuzzer case in the JSON-lines
    file ``unit`` (``{"id", "case"}`` per line)."""
    sys.path.insert(0, str(HERE))
    import sympy

    from just.fuzzing._fuzz_ops import outcome

    state = State(variant)
    timer = hasattr(signal, "setitimer")
    results: dict[str, list] = {}
    for line in Path(unit).read_text(encoding="utf-8").splitlines():
        job = json.loads(line)
        state.reset()
        if timer:
            signal.setitimer(signal.ITIMER_REAL, timeout)
        try:
            results[job["id"]] = outcome(job["case"], sympy)
        except Timeout:
            results[job["id"]] = ["timeout"]
        finally:
            if timer:
                signal.setitimer(signal.ITIMER_REAL, 0)
    return results


# Memory addresses and similar run-specific text in messages.
_ADDRESS = re.compile(r"0x[0-9a-f]{6,}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--kind", choices=("test", "doctest", "fuzz"), required=True)
    ap.add_argument("--unit", required=True)
    ap.add_argument("--variant", default="{}")
    ap.add_argument("--timeout", type=int, default=60)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    variant = json.loads(args.variant)
    if hasattr(signal, "SIGALRM"):
        signal.signal(signal.SIGALRM, _alarm)
    start = time.perf_counter()
    run = {"test": run_tests, "doctest": run_doctests, "fuzz": run_fuzz}[args.kind]
    results = run(args.unit, variant, args.timeout)
    results = {
        k: _ADDRESS.sub("0x?", v) if isinstance(v, str) else v
        for k, v in results.items()
    }
    rec = {
        "results": results,
        "seconds": round(time.perf_counter() - start, 2),
        "hashseed": os.environ.get("PYTHONHASHSEED"),
    }
    Path(args.out).write_text(json.dumps(rec), encoding="utf-8")


if __name__ == "__main__":
    main()
