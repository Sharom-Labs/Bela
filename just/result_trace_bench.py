# /// script
# requires-python = ">=3.12"
# ///
"""Disabled-path simplify benchmark; run through `just result-trace-bench`.

Run at the parent revision and after instrumentation with identical thread/CPU
settings. The first two samples warm common caches. Each timed invocation uses
fresh symbol names to avoid cross-call simplify-result memo hits. Workloads are
the existing everyday simplify_trig / simplify_rational cases plus the n=6
scaling simplify_trig_sum. No trace API is called in timed sections.
"""

import argparse
import json
import statistics
import time


def main():
    import sympy_bela.sympy as s

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", type=int, default=11)
    args = parser.parse_args()
    if args.samples < 3:
        parser.error("at least three samples required")
    x = s.Symbol("q", real=True)
    forms = [(s.sin(k * x) ** 2 + s.cos(k * x) ** 2) * x**k for k in range(1, 7)]
    forms += [
        (s.sin(x) ** 4 - s.cos(x) ** 4) / (s.sin(x) ** 2 - s.cos(x) ** 2)
        + s.tan(x) * s.cos(x),
        (x**3 + x**2 - x - 1) / (x**2 + 2 * x + 1),
    ]
    samples = []
    for offset in range(args.samples):
        start = time.perf_counter_ns()
        for j in range(12):
            y = s.Symbol(f"q_{offset}_{j}", real=True)
            for expression in forms:
                s.simplify(expression.xreplace({x: y}))
        samples.append((time.perf_counter_ns() - start) / 1e6)
    print(
        json.dumps(
            {
                "workload": "everyday simplify trig/rational + trig-sum-6 components",
                "samples_ms": samples,
                "median_ms": statistics.median(samples[2:]),
                "min_ms": min(samples[2:]),
            }
        )
    )


if __name__ == "__main__":
    main()
