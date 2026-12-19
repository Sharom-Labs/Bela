# /// script
# requires-python = ">=3.12"
# ///
"""Compare structural fact workloads with two optimized bela installations.

Run through just slots -n 1, passing a --baseline package directory containing
bela/. The current Python installation is the candidate.
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path
from statistics import median
from time import perf_counter_ns, process_time_ns


def worker():
    import sympy_bela as _native_root
    import sympy_bela.sympy as s
    from sympy_bela.sympy.core.cache import clear_cache

    def powers(k):
        return s.Pow(s.Add(s.Symbol(f"x{k}", real=True), k), 2, evaluate=False)

    def radical_products(k):
        x = s.Symbol(f"p{k}", positive=True)
        return s.Mul(s.sqrt(x + k), s.Rational(-3, k), evaluate=False)

    workloads = {
        "real-powers": (powers, ("is_real", "is_nonnegative", "is_integer")),
        "radical-products": (
            radical_products,
            ("is_negative", "is_rational", "is_finite"),
        ),
    }
    return {
        "module": str(Path(_native_root._sympy_bela.__file__).resolve()),
        "workloads": {
            name: measure(build, facts, clear_cache)
            for name, (build, facts) in workloads.items()
        },
    }


def measure(build, facts, clear_cache):
    specs = range(2, 258)

    def query(expressions):
        return [tuple(getattr(e, f) for f in facts) for e in expressions]

    cold, warm, warm_cpu = [], [], []
    reads_per_batch = 512
    query_count = reads_per_batch * len(facts) * len(specs)
    expected = query([build(k) for k in specs])
    for _ in range(11):
        clear_cache()
        start = perf_counter_ns()
        expressions = [build(k) for k in specs]
        result = query(expressions)
        cold.append((perf_counter_ns() - start) / len(specs))
        assert result == expected
        # Use a long warm sample and track CPU separately from wall time
        # so host contention is visible rather than folded into query cost.
        start, cpu_start = perf_counter_ns(), process_time_ns()
        for _ in range(reads_per_batch):
            query(expressions)
        cpu_end, end = process_time_ns(), perf_counter_ns()
        warm.append((end - start) / query_count)
        warm_cpu.append((cpu_end - cpu_start) / query_count)
        del expressions  # Do not hold the prior batch across clear_cache().
    return {
        "cold_ns_per_expression": median(cold),
        "warm_ns_per_query": median(warm),
        "warm_cpu_ns_per_query": median(warm_cpu),
        "answers": hashlib.sha256(repr(expected).encode()).hexdigest(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    args = parser.parse_args()
    runs = {"before": [], "after": []}
    baseline = args.baseline.resolve()
    for mode in "01100110" * 3:
        before = mode == "0"
        env = dict(os.environ, PYTHONHASHSEED="0")
        env.pop("BELA_STRUCTURAL_SHADOW_GUARD", None)
        env.pop("PYTHONPATH", None)
        if before:
            env["PYTHONPATH"] = str(baseline)
        out = subprocess.check_output(
            [sys.executable, __file__, "--worker"], env=env, text=True
        )
        row = json.loads(out)
        assert Path(row["module"]).is_relative_to(baseline) == before, row
        runs["before" if before else "after"].append(row)
    print(json.dumps(runs, indent=2))
    for name in runs["before"][0]["workloads"]:
        rows = {
            mode: [row["workloads"][name] for row in samples]
            for mode, samples in runs.items()
        }
        assert len({r["answers"] for samples in rows.values() for r in samples}) == 1
        for key in (
            "cold_ns_per_expression",
            "warm_ns_per_query",
            "warm_cpu_ns_per_query",
        ):
            before, after = ([r[key] for r in rows[m]] for m in ("before", "after"))
            paired = 100 * median(b / a - 1 for a, b in zip(before, after, strict=True))
            print(
                name,
                key,
                round(median(before), 2),
                round(median(after), 2),
                f"(paired {paired:+.2f}%)",
            )


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        print(json.dumps(worker()))
    else:
        main()
