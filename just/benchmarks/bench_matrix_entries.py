# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Cold whole-call matrix entry scaling, with optional exact-parent package.

Run under `just slots -n 4 -- python just/benchmarks/bench_matrix_entries.py`.
The coordinator requires four actual slots, launches children sequentially,
records every sample and checks full-representation hashes, types and shapes.
No native module is imported in the coordinator; --package isolates a baseline.
"""

import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROJECT_PYTHON = (
    ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
)

OPERATIONS = (
    "simplify",
    "applyfunc",
    "subs",
    "evalf",
    "evalf_subs",
    "diff",
    "expand",
    "doit",
)


def workload(s, name, n):
    x, y = s.symbols("x y")
    if name in ("simplify", "applyfunc"):
        entries = [
            (s.sin(x + k) ** 4 - s.cos(x + k) ** 4)
            / (s.sin(x + k) ** 2 - s.cos(x + k) ** 2)
            + ((x + y + k) ** 8 - 1) / ((x + y + k) ** 4 - 1)
            for k in range(n * n)
        ]
    elif name in ("evalf", "evalf_subs"):
        entries = [
            sum(
                (s.sin((k + j + 1) * x + s.Rational(j, 13)) + s.cos(j * y))
                / (k + j + 2)
                for j in range(1, 13)
            )
            + s.exp(x / (k + 2))
            for k in range(n * n)
        ]
        if name == "evalf":
            entries = [
                e.xreplace({x: s.Rational(1, 7), y: s.Rational(2, 9)}) for e in entries
            ]
    elif name == "doit":
        entries = [
            s.Derivative(
                sum(s.sin((j + 1) * x + y + k) / (j + 1) for j in range(16)) ** 4,
                x,
                2,
                evaluate=False,
            )
            for k in range(n * n)
        ]
    else:
        entries = [
            ((x + y + k + 1) ** 12 + (s.sin(x + j) + y) ** 8) / (x + k + 2)
            for k, j in enumerate(range(n * n))
        ]
    m = s.ImmutableMatrix(n, n, entries)
    rule = {x: s.Rational(1, 7), y: s.Rational(2, 9)}
    if name == "simplify":
        call = lambda: m.simplify()
    elif name == "applyfunc":
        call = lambda: m.applyfunc(s.simplify)
    elif name == "subs":
        call = lambda: m.subs(rule)
    elif name == "evalf":
        call = lambda: m.evalf(40)
    elif name == "evalf_subs":
        call = lambda: m.evalf(40, subs=rule)
    elif name == "diff":
        call = lambda: m.diff(x)
    elif name == "expand":
        call = lambda: m.expand()
    else:
        call = lambda: m.doit()
    return m, call


def child(args):
    if args.package:
        sys.path.insert(0, str(Path(args.package).resolve()))
    import sympy_bela as _native_root
    import sympy_bela._sympy_bela as native
    import sympy_bela.sympy as s
    from sympy_bela import _parallel
    from sympy_bela._engine import get_num_threads
    from sympy_bela.sympy.core.cache import clear_cache

    assert get_num_threads() == args.threads
    if args.package:
        assert (
            Path(_native_root.__file__)
            .resolve()
            .is_relative_to(Path(args.package).resolve())
        )
        assert (
            Path(native.__file__).resolve().is_relative_to(Path(args.package).resolve())
        )
    m, call = workload(s, args.operation, args.size)
    clear_cache()
    before = _parallel._par_regions_run()
    cpu = time.process_time()
    start = time.perf_counter()
    result = call()
    wall = time.perf_counter() - start
    cpu = time.process_time() - cpu
    regions = _parallel._par_regions_run() - before
    assert result.shape == m.shape and type(result) is type(m)
    text = s.srepr(result)
    print(
        json.dumps(
            {
                "operation": args.operation,
                "size": args.size,
                "threads": args.threads,
                "wall": wall,
                "cpu": cpu,
                "regions": regions,
                "regions_before": before,
                "digest": hashlib.sha256(text.encode()).hexdigest(),
                "result_type": type(result).__name__,
                "shape": result.shape,
                "package": _native_root.__file__,
                "extension": native.__file__,
                "nice": os.getpriority(os.PRIO_PROCESS, 0)
                if hasattr(os, "getpriority")
                else None,
                "load": os.getloadavg()[0] if hasattr(os, "getloadavg") else None,
            }
        )
    )


def main(args):
    assert int(os.environ.get("BELA_SLOTS", "0")) >= 4, "four actual slots required"
    assert not os.environ.get("BELA_BUILD_PRIORITY")
    output = Path(args.output)
    output.mkdir(parents=True, exist_ok=True)
    (output / "grant.json").write_text(
        json.dumps(
            {
                "actual": int(os.environ["BELA_SLOTS"]),
                "slot_priority": os.environ.get("BELA_SLOTS_PRIORITY"),
                "build_priority": os.environ.get("BELA_BUILD_PRIORITY"),
                "python": sys.version,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    rows = []
    versions = [("feature", None)]
    if args.baseline:
        versions.insert(0, ("parent", str(Path(args.baseline).resolve())))
    for operation in args.operations:
        for size in args.sizes:
            for run in range(3):
                for version, package in versions if run % 2 == 0 else versions[::-1]:
                    for threads in [1, 4] if run % 2 == 0 else [4, 1]:
                        cmd = [
                            str(PROJECT_PYTHON),
                            __file__,
                            "--child",
                            "--operation",
                            operation,
                            "--size",
                            str(size),
                            "--threads",
                            str(threads),
                        ]
                        if package:
                            cmd.extend(["--package", package])
                        env = dict(
                            os.environ, BELA_THREADS=str(threads), PYTHONHASHSEED="0"
                        )
                        p = subprocess.run(
                            cmd,
                            env=env,
                            capture_output=True,
                            text=True,
                            check=False,
                            timeout=240,
                            encoding="utf-8",
                        )
                        if p.returncode:
                            raise RuntimeError(f"{cmd}:\n{p.stdout}\n{p.stderr}")
                        row = json.loads(p.stdout.strip().splitlines()[-1])
                        row.update(version=version, run=run)
                        rows.append(row)
                        print(json.dumps(row), flush=True)
                        (output / "measurements.json").write_text(
                            json.dumps(rows, indent=2) + "\n",
                            encoding="utf-8",
                            newline="\n",
                        )
            group = [
                r for r in rows if r["operation"] == operation and r["size"] == size
            ]
            assert len(group) == 6 * len(versions)
            assert len({r["digest"] for r in group}) == 1, (
                operation,
                size,
                "different output",
            )
            assert all(r["regions"] == 0 for r in group if r["threads"] == 1)
    summary = []
    for operation in args.operations:
        for size in args.sizes:
            record = {"operation": operation, "size": size}
            for version, _ in versions:
                rs = [
                    r
                    for r in rows
                    if r["operation"] == operation
                    and r["size"] == size
                    and r["version"] == version
                ]
                a = statistics.median(r["wall"] for r in rs if r["threads"] == 1)
                b = statistics.median(r["wall"] for r in rs if r["threads"] == 4)
                record[version] = {
                    "serial": a,
                    "parallel": b,
                    "speedup": a / b,
                    "regions": [r["regions"] for r in rs if r["threads"] == 4],
                }
            if "parent" in record:
                record["incremental_4"] = (
                    record["parent"]["parallel"] / record["feature"]["parallel"]
                )
            summary.append(record)
    (output / "summary.json").write_text(
        json.dumps(summary, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    print(
        "PASS: all outputs, classes and shapes identical; three fresh runs per setting",
        flush=True,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--child", action="store_true")
    p.add_argument("--operation", choices=OPERATIONS)
    p.add_argument("--size", type=int, default=6)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--package")
    p.add_argument("--baseline")
    p.add_argument("--output", default="target/matrix-entries/results")
    p.add_argument(
        "--operations", nargs="+", choices=OPERATIONS, default=list(OPERATIONS)
    )
    p.add_argument("--sizes", nargs="+", type=int, default=[6, 12, 20])
    args = p.parse_args()
    child(args) if args.child else main(args)
