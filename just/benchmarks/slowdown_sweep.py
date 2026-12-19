# /// script
# requires-python = ">=3.12"
# ///
"""Guarded SymPy tests that run slower on bela than on SymPy, measured
cold and warm under identical conditions, with a pass/fail guard.

Both engines run each test through the same runner
(just/coverage/_conformance_speed_child.py over bench/sympy_suite.py's ``child``),
in fresh children on the same CPU slot, back to back in alternating order:

* cold: the test's first call in a fresh process, after its file's import
  (module import and process startup are never timed). With --per-file the
  file's tests share one child, so only the file's first test is truly cold.
* warm: repeated calls in that process, caches cleared and RNGs reseeded
  before each (outside the timer); min and median of the repeats.

A test is a "per-call" slowdown when its warm ratio (bela/SymPy, min wall)
exceeds --tolerance and bela takes more than --floor seconds longer, and a
"one-time" cost when only the cold call is slower, by more than --cold-floor (lazy imports, table builds,
registration, first-use initialisation; the cold modules column counts the
modules imported by that first call). Flagged tests are re-measured
(--confirm rounds, best result kept) so machine load cannot fail them.

    uv run just/benchmarks/slowdown_sweep.py                       # top 100 by gate ratio
    uv run just/benchmarks/slowdown_sweep.py --top 0 --min-ratio 1 # every gate ratio > 1
    uv run just/benchmarks/slowdown_sweep.py FILE::TEST ...        # named tests
    uv run just/benchmarks/slowdown_sweep.py --all --per-file      # every guarded test
    uv run just/benchmarks/slowdown_sweep.py --check ...           # fail on a slowdown
    uv run just/benchmarks/slowdown_sweep.py --compare OLD.json    # before/after table
    uv run just/benchmarks/slowdown_sweep.py --report NEW.json --compare OLD.json

Candidates by gate ratio come from target/suite_times.json (the last guard
run) and target/sympy_times.json (cached SymPy baselines). Results go to
target/slowdown_sweep.json (--output). Tests listed in
tests/py/slowdown_allowlist.txt (``FILE::TEST  # reason``) are reported but
never fail --check; add one only for a proven measurement artifact.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import statistics
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor

import slots

from just.benchmarks.sympy_ground import SYMPY_ENGINES, fastest_sympy, timing_engines
from just.coverage._conformance_speed import ROOT, run_engine

GUARD = ROOT / "tests" / "py" / "sympy_suite_passing.txt"
ALLOW = ROOT / "tests" / "py" / "slowdown_allowlist.txt"
OUTPUT = ROOT / "target" / "slowdown_sweep.json"
FLOOR = 1e-7  # seconds: denominators below this are timer noise


def guarded() -> list[str]:
    return sorted(set(GUARD.read_text(encoding="utf-8").split()))


def allowlist() -> dict[str, str]:
    allowed = {}
    if ALLOW.exists():
        for line in ALLOW.read_text(encoding="utf-8").splitlines():
            key, _, reason = line.partition("#")
            if key.strip():
                allowed[key.strip()] = reason.strip()
    return allowed


def gate_ratios() -> list[tuple[float, str]]:
    """(bela/SymPy ratio, FILE::TEST) from the last guard run's times."""
    from just.testing import test_report

    ours = json.loads(
        (ROOT / "target" / "suite_times.json").read_text(encoding="utf-8")
    )
    version, _ = test_report.sympy_info()
    cache = test_report.CACHE
    known = (
        json.loads(cache.read_text(encoding="utf-8")).get(version, {})
        if cache.exists()
        else {}
    )
    test_report.seed_baselines(known, version)
    names = set(guarded())
    out = []
    for rel, tests in ours.items():
        for name, t in tests.items():
            key = f"{rel}::{name}"
            if key in names and known.get(key, 0) > 0:
                out.append((t / known[key], key))
    return sorted(out, reverse=True)


def candidates(args) -> list[str]:
    if args.tests:
        names = set(guarded())
        picked = []
        items = []
        for item in args.tests:  # @FILE: one test or prefix per line
            if item.startswith("@"):
                items += Path(item[1:]).read_text(encoding="utf-8").split()
            else:
                items.append(item)
        for item in items:
            if "::" in item:
                picked.append(item)
            else:  # a file or directory prefix
                picked += [k for k in sorted(names) if k.startswith(item)]
        return picked
    if args.all:
        return guarded()
    ranked = [k for r, k in gate_ratios() if r > args.min_ratio]
    return ranked[: args.top] if args.top else ranked


class Opts:
    """What _conformance_speed.run_engine reads."""

    def __init__(self, args):
        self.min_time = args.min_time
        self.max_repeats = args.repeats
        self.test_timeout = 300
        self.file_timeout = 1800


def with_baseline(row):
    warm = fastest_sympy(row, "min")
    cold = fastest_sympy(row, "cold")
    if warm and cold:
        row["sympy"] = warm[1] | {
            "cold": cold[1]["cold"],
            "modules": cold[1]["modules"],
        }
        row["fastest_sympy"] = {"warm": warm[0], "cold": cold[0]}
    return row


def measure_group(rel: str, names: list[str], opts, flip: bool) -> dict:
    order = timing_engines(("sympy", "sympy_bela"))
    if flip:
        order = tuple(reversed(order))
    runs = {engine: run_engine(engine, rel, names, opts) for engine in order}
    rows = {}
    for name in names:
        row = {}
        for engine, (speed, results) in runs.items():
            if results.get(name) != "pass" or name not in speed:
                row["error"] = f"{engine}: {results.get(name, 'not run')}"[:200]
                break
            t = speed[name]
            row[engine] = {
                "cold": t["cold"]["wall"],
                "modules": t["cold"]["modules"],
                "min": min(t["wall"]),
                "median": statistics.median(t["wall"]),
                "repeats": len(t["wall"]),
            }
        rows[f"{rel}::{name}"] = with_baseline(row)
    return rows


def groups(keys: list[str], per_file: bool) -> list[tuple[str, list[str]]]:
    if not per_file:
        return [(k.split("::")[0], [k.split("::")[1]]) for k in keys]
    by_file: dict[str, list[str]] = {}
    for k in keys:
        rel, name = k.split("::")
        by_file.setdefault(rel, []).append(name)
    return list(by_file.items())


def measure(keys: list[str], args, label: str) -> dict:
    opts = Opts(args)
    todo = groups(keys, args.per_file)
    out: dict[str, dict] = {}
    with (
        slots.allot(args.jobs, "slowdown sweep") as jobs,
        ThreadPoolExecutor(max_workers=jobs) as pool,
    ):
        futures = [
            pool.submit(measure_group, rel, names, opts, i % 2 == 1)
            for i, (rel, names) in enumerate(todo)
        ]
        for i, future in enumerate(futures, 1):
            out.update(future.result())
            print(f"\r{label}: {i}/{len(todo)}", end="", file=sys.stderr, flush=True)
    print(file=sys.stderr)
    return out


def ratios(row: dict) -> dict:
    a, b = row["sympy_bela"], row["sympy"]
    return {
        "cold": a["cold"] / max(b["cold"], FLOOR),
        "warm": a["min"] / max(b["min"], FLOOR),
        "cold_excess": a["cold"] - b["cold"],
        "warm_excess": a["min"] - b["min"],
    }


def classify(row: dict, args) -> str:
    if "error" in row:
        return "error"
    r = ratios(row)
    if r["warm"] > args.tolerance and r["warm_excess"] > args.floor:
        return "per-call"
    if r["cold"] > args.tolerance and r["cold_excess"] > args.cold_floor:
        return "one-time"
    return "ok"


def better(old: dict, new: dict) -> dict:
    """The re-measured row keeps each engine's best (load only slows)."""
    if "error" in old or "error" in new:
        return new if "error" not in new else old
    merged = {}
    peers = (
        SYMPY_ENGINES
        if all(e in old and e in new for e in SYMPY_ENGINES)
        else ("sympy",)
    )
    for engine in (*peers, "sympy_bela"):
        a, b = old[engine], new[engine]
        merged[engine] = {
            "cold": min(a["cold"], b["cold"]),
            "modules": a["modules"],
            "min": min(a["min"], b["min"]),
            "median": min(a["median"], b["median"]),
            "repeats": a["repeats"] + b["repeats"],
        }
    return with_baseline(merged)


def ms(t: float) -> str:
    return f"{t * 1e3:9.3f}"


def table(rows: dict, args, before: dict | None) -> None:
    allowed = allowlist()
    head = (
        f"{'cold ms rs':>10} {'cold ms py':>10} {'cold x':>7} {'mods':>5} "
        f"{'warm ms rs':>10} {'warm ms py':>10} {'warm x':>7}"
    )
    if before:
        head += f" {'was cold x':>10} {'was warm x':>10}"
    print(f"{head}  class      test")
    order = sorted(
        rows, key=lambda k: -ratios(rows[k])["warm"] if "error" not in rows[k] else 0
    )
    for key in order:
        row = rows[key]
        kind = classify(row, args)
        if "error" in row:
            print(f"{'':>70}  error      {key}: {row['error']}")
            continue
        r = ratios(row)
        line = (
            f"{ms(row['sympy_bela']['cold']):>10} {ms(row['sympy']['cold']):>10} "
            f"{r['cold']:6.1f}x {row['sympy_bela']['modules']:5d} "
            f"{ms(row['sympy_bela']['min']):>10} {ms(row['sympy']['min']):>10} "
            f"{r['warm']:6.2f}x"
        )
        if before:
            old = before.get(key)
            if old and "error" not in old:
                o = ratios(old)
                line += f" {o['cold']:9.1f}x {o['warm']:9.2f}x"
            else:
                line += f" {'-':>10} {'-':>10}"
        mark = " (allowed)" if key in allowed and kind != "ok" else ""
        print(f"{line}  {kind:10} {key}{mark}")
    counts: dict[str, int] = {}
    for row in rows.values():
        kind = classify(row, args)
        counts[kind] = counts.get(kind, 0) + 1
    print(
        f"{len(rows)} tests: "
        + ", ".join(f"{n} {k}" for k, n in sorted(counts.items()))
        + f" (tolerance {args.tolerance}x, floors {args.floor * 1e6:.0f}us warm,"
        f" {args.cold_floor * 1e3:g}ms cold)"
    )


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__.split("\n\n", 1)[1],
    )
    ap.add_argument("tests", nargs="*", help="FILE::TEST, or file/dir prefixes")
    ap.add_argument("--all", action="store_true", help="every guarded test")
    ap.add_argument("--top", type=int, default=100, help="0: no limit")
    ap.add_argument("--min-ratio", type=float, default=1.0)
    ap.add_argument("--per-file", action="store_true", help="one child per file")
    ap.add_argument("--repeats", type=int, default=20, help="max warm repeats")
    ap.add_argument("--min-time", type=float, default=0.2, help="warm CPU budget")
    ap.add_argument("--tolerance", type=float, default=1.10)
    ap.add_argument("--floor", type=float, default=20e-6, help="warm seconds")
    ap.add_argument(
        "--cold-floor",
        type=float,
        default=1e-3,
        help="cold seconds: a first call's page faults alone vary by ~1ms",
    )
    ap.add_argument("--confirm", type=int, default=2, help="re-measure rounds")
    ap.add_argument("--jobs", "-j", type=int, default=1)
    ap.add_argument("--check", action="store_true", help="fail on a slowdown")
    ap.add_argument("--warm-only", action="store_true", help="--check ignores cold")
    ap.add_argument("--compare", type=Path, help="earlier --output to compare")
    ap.add_argument("--output", type=Path, default=OUTPUT)
    ap.add_argument("--report", type=Path, help="print an earlier --output only")
    args = ap.parse_args()

    if args.report:
        before = (
            json.loads(args.compare.read_text(encoding="utf-8"))
            if args.compare
            else None
        )
        table(json.loads(args.report.read_text(encoding="utf-8")), args, before)
        return 0
    keys = candidates(args)
    if not keys:
        print("no candidate tests")
        return 0
    started = time.perf_counter()
    rows = measure(keys, args, "sweep")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(rows, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    args.per_file = False  # confirmation: each flagged test in a fresh child
    for round_ in range(args.confirm):
        flagged = [
            k for k, r in rows.items() if classify(r, args) not in ("ok", "error")
        ]
        if not flagged:
            break
        again = measure(flagged, args, f"confirm {round_ + 1}")
        for k, r in again.items():
            rows[k] = better(rows[k], r)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(rows, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    before = (
        json.loads(args.compare.read_text(encoding="utf-8")) if args.compare else None
    )
    table(rows, args, before)
    print(f"{time.perf_counter() - started:.0f}s; results in {args.output}")
    if not args.check:
        return 0
    allowed = allowlist()
    failing = [
        k
        for k, r in rows.items()
        if k not in allowed
        and classify(r, args)
        in (("per-call",) if args.warm_only else ("per-call", "one-time"))
    ]
    for k in failing:
        print(f"SLOWER THAN SYMPY: {k}")
    return 1 if failing else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as e:
        sys.exit(e.returncode)
