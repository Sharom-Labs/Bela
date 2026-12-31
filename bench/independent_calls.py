"""Time integrate_many and solve_many against the corresponding Python loops.

Run on a built checkout: python bench/independent_calls.py
Each child gets at most five seconds, including setup and result validation.
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import time

SIZES = (1, 10, 1000)
THREAD_COUNTS = (1, 2)
TIMEOUT = 5


def child(operation, size, threads, method):
    from sympy_bela import _parallel, integrate_many, set_num_threads, solve_many
    from sympy_bela.sympy import integrate, solve, srepr, symbols

    x = symbols("x")
    if operation == "integrate":
        scalar, batch = integrate, integrate_many
        source = [(x + i) ** 5 + x**7 + i * x for i in range(1, size + 1)]
    else:
        scalar, batch = solve, solve_many
        source = [
            (x - i) * (x + i + 1) * (x - i - 1) * (x + i + 2)
            for i in range(1, size + 1)
        ]
    with set_num_threads(threads):
        scalar(x, x)  # Warm binding, not the workload.
        initial = _parallel._par_regions_run()
        start = time.perf_counter()
        result = (
            batch(source, x) if method == "batch" else [scalar(f, x) for f in source]
        )
        elapsed = time.perf_counter() - start
        regions = _parallel._par_regions_run() - initial
    print(json.dumps([elapsed, regions, list(map(srepr, result))]))


def sample(operation, size, threads, method):
    try:
        process = subprocess.run(
            [
                sys.executable,
                __file__,
                "--child",
                operation,
                str(size),
                str(threads),
                method,
            ],
            env=dict(os.environ, PYTHONHASHSEED="0"),
            check=True,
            capture_output=True,
            text=True,
            timeout=TIMEOUT,
        )
    except subprocess.TimeoutExpired:
        return None
    return json.loads(process.stdout)


def measure(operation, size, repeats):
    samples = {
        (threads, method): []
        for threads in THREAD_COUNTS
        for method in ("loop", "batch")
    }
    expected = None
    for _ in range(repeats):
        for (threads, method), series in samples.items():
            result = sample(operation, size, threads, method)
            if result is None:
                series.append(None)
                continue
            elapsed, regions, structure = result
            if expected is None:
                expected = structure
            assert expected == structure, (operation, size, threads, method)
            series.append((elapsed, regions))

    for threads in THREAD_COUNTS:
        row = {}
        active_regions = set()
        for method in ("loop", "batch"):
            series = samples[threads, method]
            if any(s is None for s in series):
                row[method] = None
            else:
                row[method] = statistics.median(s[0] for s in series)
                if method == "batch":
                    active_regions = {s[1] for s in series}
        loop, batch = row["loop"], row["batch"]

        def fmt(t):
            return "timeout" if t is None else f"{1000 * t:.3f} ms"

        ratio = "n/a" if loop is None or batch is None else f"{loop / batch:.2f}x"
        print(
            f"{operation:<9} {size:4d} {threads}t: loop {fmt(loop):>10}; "
            f"batch {fmt(batch):>10}; {ratio}; batch regions {sorted(active_regions)}",
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--child", nargs=4, help=argparse.SUPPRESS)
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if args.child:
        operation, size, threads, method = args.child
        child(operation, int(size), int(threads), method)
        return
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    for operation in ("integrate", "solve"):
        for size in SIZES:
            measure(operation, size, args.repeats)


if __name__ == "__main__":
    main()
