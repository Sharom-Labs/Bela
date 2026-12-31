"""Measure 40 nontrivial scalar integrals and ordered native batches.

Run against a built checkout. Use --baseline-pythonpath to compare the
single-call instruction count with a previous build of the same profile.
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

from independent_calls import availability, cpu_ticks

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "just" / "benchmarks"))
from speed_counters import delta, reader, stamp


def workload():
    from sympy_bela.sympy import cos, exp, log, oo, sin, sqrt, symbols

    x, a = symbols("x a")
    u = symbols("u", positive=True)
    return [
        *(
            (
                (1 + k * x - 5 * x**2 - 3 * x**3)
                / ((x**2 + 1) ** 2 * (x**2 + x + 1) ** 2),
                x,
            )
            for k in range(1, 13)
            if k != 8
        ),
        *((exp(-k * x**3), x) for k in range(2, 14) if k not in (8, 12)),
        *((log(x) / (x + k * a), x) for k in range(1, 7)),
        *((1 / (x**3 + k * x + 1), x) for k in range(1, 9)),
        (sin(x) ** 5 / x, x),
        (cos(x) ** 3 / x, x),
        (log(1 + x**2) / (1 + x**2), (x, 0, oo)),
        (log(1 + x) / x**2, (x, 1, oo)),
        (u**2 * sqrt(25 - u**2), (u, -5, 5)),
    ]


def child(method, threads):
    from sympy_bela import _parallel, integrate_many, set_num_threads
    from sympy_bela.sympy import Integral, integrate, sin, srepr, symbols

    requests = workload()
    assert len(requests) == 40
    x = symbols("x")
    counter = reader()
    individual = []
    with set_num_threads(threads):
        # Warm the rule deck once, without solving a timed request.
        integrate(sin(x) / (x + 1), x)
        regions = _parallel._par_regions_run()
        start = stamp(counter)
        if method == "batch":
            values = integrate_many(requests)
        elif method == "loop":
            values = [integrate(*args) for args in requests]
        else:
            values = []
            for args in requests:
                begin = stamp(counter)
                values.append(integrate(*args))
                individual.append(delta(begin, counter)["wall_ns"] / 1e9)
        metrics = delta(start, counter)
        regions = _parallel._par_regions_run() - regions
    assert all(not value.has(Integral) for value in values)
    return {
        "ms": metrics["wall_ns"] / 1e6,
        "instructions": metrics["instructions"],
        "regions": regions,
        "forms": list(map(srepr, values)),
        "individual_s": individual,
    }


def sample(method, threads, pythonpath=None):
    env = dict(os.environ, BELA_THREADS=str(threads), PYTHONHASHSEED="0")
    if pythonpath is not None:
        env["PYTHONPATH"] = pythonpath
    p = subprocess.run(
        [sys.executable, __file__, "--child", method, str(threads)],
        env=env,
        capture_output=True,
        text=True,
        timeout=130,
        check=False,
    )
    if p.returncode:
        raise RuntimeError(p.stderr)
    return json.loads(p.stdout)


def run(repeats, baseline, calibrate):
    if calibrate:
        result = sample("calibrate", 1)
        del result["forms"]
        print(json.dumps(result), flush=True)
        return
    expected = None
    medians = {}
    groupings = [
        (threads, [("loop", threads, None), ("batch", threads, None)])
        for threads in (1, 2, 4)
    ]
    if baseline:
        groupings.insert(0, ("scalar", [("loop", 1, baseline), ("loop", 1, None)]))
    for rep in range(repeats):
        for label, pair in groupings:
            before = cpu_ticks()
            order = (0, 1) if rep % 2 == 0 else (1, 0)
            results = [None, None]
            for i in order:
                result = sample(*pair[i])
                forms = result.pop("forms")
                if expected is None:
                    expected = forms
                assert forms == expected, (label, i)
                del result["individual_s"]
                results[i] = result
            idle = availability(before, cpu_ticks())
            print(
                json.dumps(
                    {
                        "pair": rep + 1,
                        "group": label,
                        "order": order,
                        "samples": results,
                        "idle": idle,
                    }
                ),
                flush=True,
            )
            medians.setdefault(label, []).append(results)

    def median(rows, i, metric):
        samples = [row[i][metric] for row in rows]
        return statistics.median(samples) if None not in samples else None

    for label, rows in medians.items():
        print(
            json.dumps(
                {
                    "group": label,
                    "median": [
                        {
                            metric: median(rows, i, metric)
                            for metric in ("ms", "instructions", "regions")
                        }
                        for i in (0, 1)
                    ],
                }
            ),
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--baseline-pythonpath")
    parser.add_argument("--calibrate", action="store_true")
    parser.add_argument("--child", nargs=2, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.child:
        method, threads = args.child
        print(json.dumps(child(method, int(threads))))
    else:
        if args.repeats < 1:
            parser.error("--repeats must be positive")
        run(args.repeats, args.baseline_pythonpath, args.calibrate)


if __name__ == "__main__":
    main()
