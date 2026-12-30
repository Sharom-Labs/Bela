"""Compare scalar and two-thread list integration in fresh processes.

Run on a built checkout: python bench/integrate_many.py
Only cases taking 0.1 to 2 seconds on their own are timed in the list.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time
import timeit

from sympy_bela import _parallel, integrate_many, set_num_threads
from sympy_bela.sympy import (
    Dummy,
    Rational,
    atan,
    cos,
    exp,
    integrate,
    log,
    sin,
    sqrt,
    srepr,
    symbols,
)

x = symbols("x")
CASES = [
    sqrt(1 + x**2) / (1 + x**4),
    1 / (x**8 + x**3 + x + 1),
    sin(x**2) * exp(-x),
    log(x) ** 3 / (1 + x**2),
    atan(x) ** 2 / (1 + x**4),
    sin(x) ** 3 / sqrt(2 + cos(x)),
    (x**3 + 3 * x + 1) ** Rational(1, 3),
    log(1 + x) * log(1 - x) / (1 + x**2),
    x * sqrt(x**3 + x + 1),
    log(cos(x)) / (2 + sin(x) ** 2),
    x ** Rational(1, 3) * (1 + 2 * x**4) ** Rational(-3, 4),
    sqrt(x * x + 2) / (x**3 + 1),
    log(x) * sin(x**2),
    atan(x) * log(1 + x**2),
    sin(x) * exp(x**2),
    sin(x**2) * cos(x**3),
    sin(x + sin(x)),
    atan(x) * exp(x),
]


def measure(mode, indices):
    fs = [CASES[i] for i in indices]
    set_num_threads(2 if mode == "parallel" else 1)
    # Initialize the binding without warming any integral in the workload.
    integrate(sin(x), x)
    marker = Dummy("marker").dummy_index
    before = _parallel._par_regions_run()
    w0, c0 = time.perf_counter(), time.process_time()
    results = (
        integrate_many(fs, x) if mode == "parallel" else [integrate(f, x) for f in fs]
    )
    wall, cpu = time.perf_counter() - w0, time.process_time() - c0

    def snapshot(r):
        # The process-wide offset is different in each fresh interpreter.
        structure = re.sub(
            r"dummy_index=(\d+)",
            lambda m: f"dummy_index={int(m[1]) - marker}",
            srepr(r),
        )
        return type(r).__name__, str(r), structure

    print(
        json.dumps(
            {
                "wall": wall,
                "cpu": cpu,
                "regions": _parallel._par_regions_run() - before,
                "results": [snapshot(r) for r in results],
            }
        )
    )


def fresh(mode, indices, timeout):
    p = subprocess.run(
        [sys.executable, __file__, "--child", mode, *map(str, indices)],
        env=dict(os.environ, PYTHONHASHSEED="0"),
        capture_output=True,
        text=True,
        check=True,
        timeout=timeout,
    )
    return json.loads(p.stdout)


def measure_small():
    """Compare warm requests with the same small scalar loop."""
    set_num_threads(2)
    for fs in ([x], [x, x**2, x**3]):
        before = _parallel._par_regions_run()

        def scalar(fs=fs):
            return [integrate(f, x) for f in fs]

        def batch(fs=fs):
            return integrate_many(fs, x)

        assert scalar() == batch()
        repeats, calls = 3, 3000
        scalar_samples, batch_samples = [], []
        for _ in range(repeats):
            scalar_samples.append(timeit.timeit(scalar, number=calls))
            batch_samples.append(timeit.timeit(batch, number=calls))
        assert _parallel._par_regions_run() == before
        print(
            f"{len(fs)} small expressions: "
            f"{min(scalar_samples) * 1e6 / calls:.2f} µs scalar, "
            f"{min(batch_samples) * 1e6 / calls:.2f} µs batch per call"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--child", choices=["serial", "parallel"], help=argparse.SUPPRESS
    )
    parser.add_argument("indices", nargs="*", type=int)
    args = parser.parse_args()
    if args.child:
        measure(args.child, args.indices)
        return

    selected = []
    for i in args.indices or range(len(CASES)):
        try:
            info = fresh("serial", [i], timeout=3)
        except subprocess.TimeoutExpired:
            continue
        if 0.1 <= info["wall"] <= 2:
            selected.append(i)
            print(
                f"{i}: {info['wall']:.3f}s wall, {info['cpu']:.3f}s CPU: {CASES[i]}",
                flush=True,
            )
        if len(selected) == 6:
            break
    if len(selected) < 2:
        raise SystemExit("Not enough cases in the target latency range.")

    results = {}
    for mode in ("serial", "parallel"):
        load = os.getloadavg()[0]
        result = fresh(mode, selected, timeout=25)
        results[mode] = result
        print(
            f"{mode}: {result['wall']:.3f}s wall, {result['cpu']:.3f}s CPU, "
            f"regions={result['regions']}, one-minute load={load:.2f}"
        )
    assert results["serial"]["results"] == results["parallel"]["results"]
    assert results["parallel"]["regions"] > 0
    print(f"Speedup: {results['serial']['wall'] / results['parallel']['wall']:.2f}x")
    measure_small()


if __name__ == "__main__":
    main()
