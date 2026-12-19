# /// script
# requires-python = ">=3.12"
# ///
"""Compare one upstream test on both engines, with fresh-process and warm samples.

Imports are outside the test timer. Every invocation must pass. Warm samples
intentionally retain within-process caches; each cold sample gets a fresh child.
CPU samples count the child's process (all threads), not its subprocesses.
--seed gives both engines the same random corpus, reseeding outside each timer.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import importlib.util
import json
import os
import statistics
from time import perf_counter, process_time

import slots

from just.benchmarks.sympy_ground import (
    check_ground_types,
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_module,
)

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def seed_generators(engine, seed):
    """Align ambient and engine RNGs without changing normal suite randomness."""
    import random

    random.seed(seed)
    name = "sympy_bela._random" if engine == "sympy_bela" else "sympy.core.random"
    importlib.import_module(name).seed(seed)


def child(args):
    sys.path.insert(0, str(ROOT / "bench"))
    import sympy
    import sympy.testing.pytest as framework
    import sympy_suite as suite

    if args.child == "sympy":
        check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
    run = suite.run_test

    def measure(fn, framework):
        elapsed, cpu = [], []
        for invocation in range(1 + args.warm):
            if getattr(args, "seed", None) is not None:
                seed_generators(args.child, args.seed + invocation)
            cpu_started = process_time()
            started = perf_counter()
            run(fn, framework)
            elapsed.append(perf_counter() - started)
            cpu.append(process_time() - cpu_started)
        print(
            "MATCHED_TIMES "
            + json.dumps(
                {
                    "cold": elapsed[0],
                    "warm": elapsed[1:],
                    "cpu": {"cold": cpu[0], "warm": cpu[1:]},
                }
            ),
            flush=True,
        )

    if args.child == "sympy_bela":
        suite.run_test = measure
        suite.child(args.file, only=[args.test])
    else:
        path = Path(sympy.__file__).parent / args.file
        spec = importlib.util.spec_from_file_location("matched_upstream_test", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        measure(getattr(module, args.test), framework)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file")
    parser.add_argument("test")
    parser.add_argument(
        "--samples", type=int, default=5, help="fresh processes per engine"
    )
    parser.add_argument(
        "--warm", type=int, default=10, help="additional invocations per process"
    )
    parser.add_argument("--output", type=Path)
    parser.add_argument(
        "--seed", type=int, help="same RNG seed per engine; incremented per invocation"
    )
    parser.add_argument("--child", choices=("sympy", "sympy_bela"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.samples < 1 or args.warm < 1:
        parser.error("--samples and --warm must be positive")
    if args.child:
        child(args)
        return
    engines = timing_engines(("sympy", "sympy_bela"))
    results = {engine: [] for engine in engines}
    for sample in range(args.samples):
        # Alternate order to avoid consistently giving one engine the
        # warmer filesystem cache or a cooler CPU.
        for engine in engines if sample % 2 == 0 else reversed(engines):
            result = slots.run(
                [
                    str(PY),
                    __file__,
                    args.file,
                    args.test,
                    "--child",
                    timing_module(engine),
                    "--warm",
                    str(args.warm),
                    *([] if args.seed is None else ["--seed", str(args.seed)]),
                ],
                cwd=ROOT,
                env=timing_env(
                    engine, dict(os.environ, PYTHONHASHSEED="0", SYMPY_SUITE_SLOW="1")
                ),
                capture_output=True,
                text=True,
                timeout=180,
                check=True,
            )
            timings = [
                json.loads(line.removeprefix("MATCHED_TIMES "))
                for line in result.stdout.splitlines()
                if line.startswith("MATCHED_TIMES ")
            ]
            if len(timings) != 1:
                raise RuntimeError(
                    f"{engine} benchmark failed: {result.stdout}\n{result.stderr}"
                )
            results[engine].append(timings[0])
    path = args.output or ROOT / "target/profiles" / f"{args.test}-matched.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(
            {
                "file": args.file,
                "test": args.test,
                "seed": args.seed,
                "results": results,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    print(f"{args.file}::{args.test} ({args.samples} fresh processes per engine)")
    medians = {}
    for engine, rows in results.items():
        cold = statistics.median(row["cold"] for row in rows)
        warm = statistics.median(t for row in rows for t in row["warm"])
        medians[engine] = {"cold": cold, "warm": warm}
        print(
            f"{engine:6}: cold {cold * 1000:.4f}ms; warm {warm * 1000:.4f}ms (medians)"
        )
        if all("cpu" in row for row in rows):
            cpu_cold = statistics.median(row["cpu"]["cold"] for row in rows)
            cpu_warm = statistics.median(t for row in rows for t in row["cpu"]["warm"])
            print(
                f"        process CPU: cold {cpu_cold * 1000:.4f}ms; warm {cpu_warm * 1000:.4f}ms"
            )
    for phase in ("cold", "warm"):
        peer, data = fastest_sympy(medians, phase)
        print(f"bela/{peer}: {phase} {medians['sympy_bela'][phase] / data[phase]:.2f}x")
    print(f"Samples: {path}")


if __name__ == "__main__":
    main()
