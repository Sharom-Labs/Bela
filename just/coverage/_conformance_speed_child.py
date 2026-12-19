"""Time SymPy test functions on one engine, inside the project venv.

    python just/coverage/_conformance_speed_child.py --engine sympy core/tests/test_arit.py test_a test_b

Both engines go through the same runner, bench/sympy_suite.py's ``child``
(test selection in definition order, parametrized cases, SIGALRM timeouts,
outcome classification). For ``--engine sympy_bela`` it installs the usual
``sympy.*`` -> bela redirection; for ``--engine sympy`` the redirection and
the bela deprecation shim and reviewed adoption expectations are disabled,
so real SymPy runs its own unmodified tests.

Each selected test runs once untimed (the warm-up: lazy imports, first-call
initialisation), then is timed until it has used ``--min-time`` CPU seconds
or run ``--max-repeats`` times. Before the warm-up and before every timed run
the engine's caches are cleared (including those SymPy's ``clear_cache``
keeps, so both engines start cold) and the RNGs reseeded, outside the timer;
the cyclic GC runs once, before the warm-up. A test faster than a
millisecond is timed over a batch of back-to-back runs. Module import and process startup are never
timed. One ``SPEED {json}`` line per test that completed (its ``cold`` entry:
the warm-up's CPU and wall time and how many modules it imported), then the
runner's ``RESULTS`` line.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import gc
import importlib
import json
import os
import random
from time import perf_counter, process_time

ROOT = Path(__file__).resolve().parents[2]
BATCH_TIME = 1e-3  # seconds; shorter tests are timed in batches


# Caches SymPy's clear_cache() leaves alone (module, attribute). Cleared
# too, on whichever engine has them, so both start equally cold: without
# this SymPy kept its CRootOf intervals and factorizations from the warm-up
# while bela's clear_cache dropped its own.
EXTRA_CACHES = (
    ("polys.rootoftools", "_reals_cache"),
    ("polys.rootoftools", "_complexes_cache"),
    ("ntheory.factor_", "factor_cache"),
)


def clearer(engine: str):
    clear = importlib.import_module(f"{engine}.core.cache").clear_cache
    extras = []
    for module, name in EXTRA_CACHES:
        try:
            cache = getattr(importlib.import_module(f"{engine}.{module}"), name)
        except (ImportError, AttributeError):
            continue
        if hasattr(cache, "clear"):
            extras.append(cache.clear)

    def clear_all() -> None:
        clear()
        for extra in extras:
            extra()

    return clear_all


def seeder(engine: str):
    name = "sympy_bela._random" if engine == "sympy_bela" else "sympy.core.random"
    module = importlib.import_module(name)

    def seed(value: int) -> None:
        random.seed(value)
        module.seed(value)

    return seed


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--engine", choices=("sympy", "sympy_bela"), required=True)
    ap.add_argument("--min-time", type=float, default=0.05)
    ap.add_argument("--max-repeats", type=int, default=5)
    ap.add_argument("--timeout", type=int, default=300, help="seconds per test")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("file")
    ap.add_argument("tests", nargs="*")
    args = ap.parse_args()
    if args.engine == "sympy":
        from just.benchmarks.sympy_ground import check_ground_types

        check_ground_types(os.environ.get("SYMPY_GROUND_TYPES", "python"))

    sys.path.insert(0, str(ROOT / "bench"))
    import sympy_suite as suite

    suite.TIMEOUT = args.timeout  # the warm-up and repeats share one alarm
    run = suite.run_test
    hooks = {}

    def prepare() -> None:
        if not hooks:  # after the redirection, inside the first test
            hooks.update(clear=clearer(args.engine), seed=seeder(args.engine))
        hooks["clear"]()
        hooks["seed"](args.seed)

    def measure(fn, framework) -> None:
        # One collection before the warm-up, none before a timed run: a
        # collection just before the timer added 25-40 us to whatever ran
        # next, which dominated the sub-millisecond tests.
        gc.collect()
        prepare()
        loaded = len(sys.modules)
        c0, w0 = process_time(), perf_counter()
        run(fn, framework)  # warm-up; a failure propagates to the runner
        cold_wall = perf_counter() - w0
        warm = process_time() - c0
        cold = {"cpu": warm, "wall": cold_wall, "modules": len(sys.modules) - loaded}
        # A test under BATCH_TIME is timed over several back-to-back runs
        # (no cache clearing between them, the same on both engines), so
        # the timer's own resolution and per-run overheads don't dominate.
        batch = (
            1 if warm >= BATCH_TIME else min(1000, int(BATCH_TIME / max(warm, 1e-6)))
        )
        cpu, wall = [], []
        while True:
            prepare()
            c0, w0 = process_time(), perf_counter()
            for _ in range(batch):
                run(fn, framework)
            wall.append((perf_counter() - w0) / batch)
            cpu.append((process_time() - c0) / batch)
            if len(cpu) >= args.max_repeats or sum(cpu) * batch >= args.min_time:
                break
        line = json.dumps({"test": fn.__name__, "cpu": cpu, "wall": wall, "cold": cold})
        print("SPEED " + line, flush=True)

    suite.run_test = measure
    suite.child(args.file, only=args.tests or None, engine=args.engine)


if __name__ == "__main__":
    main()
