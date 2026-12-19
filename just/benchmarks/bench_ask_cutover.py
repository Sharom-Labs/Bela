# /// script
# requires-python = ">=3.12"
# ///
"""Measure fixed ask-heavy workloads using the selected bela installation.

Run with the project Python; PYTHONPATH can select a saved pre-cutover
installation. Check that the module paths and result hashes match the
intended comparison before interpreting timings.
"""

import hashlib
import json
from pathlib import Path
from statistics import median
from time import perf_counter_ns

import sympy_bela as _native_root
import sympy_bela.sympy as s
from sympy_bela.sympy.core.cache import clear_cache


def run(calls):
    return [f(*args) for f, args in calls]


def main():
    x, y = s.symbols("x y", real=True)
    p = s.Symbol("p", positive=True)
    z = s.Symbol("z")
    workloads = {
        "refine-sign-abs": [
            (s.refine, (s.Abs(k * x - y) + s.sign(k * x - y), s.Q.positive(k * x - y)))
            for k in range(2, 12)
        ],
        "refine-radicals": [
            (s.refine, (s.sqrt((k * z) ** 2), s.Q.positive(z))) for k in range(2, 12)
        ],
        "solve-positive-roots": [(s.solve, (p**2 - k, p)) for k in range(2, 12)],
        "solve-real-radical": [(s.solve, (s.sqrt(x + k) - y, x)) for k in range(2, 12)],
    }
    results = {}
    for name, calls in workloads.items():
        values = run(calls)
        cold, warm = [], []
        for _ in range(7):
            clear_cache()
            start = perf_counter_ns()
            run(calls)
            cold.append((perf_counter_ns() - start) / len(calls))
            start = perf_counter_ns()
            for _ in range(4):
                run(calls)
            warm.append((perf_counter_ns() - start) / (4 * len(calls)))
        results[name] = {
            "cold_us": median(cold) / 1000,
            "warm_us": median(warm) / 1000,
            "result": hashlib.sha256(repr(values).encode()).hexdigest(),
            "preview": repr(values[0]),
        }
    print(
        json.dumps(
            {
                "module": str(Path(_native_root._sympy_bela.__file__).resolve()),
                "workloads": results,
            }
        )
    )


if __name__ == "__main__":
    main()
