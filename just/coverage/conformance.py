# /// script
# requires-python = ">=3.12"
# ///
"""Drop-in scoreboard: how far bela is from SymPy 1.14, per SymPy module.

Correctness reuses the existing tools (each keeps its output under
target/conformance/):
  tests     bench/sympy_suite.py --all --list-passing vs every SymPy test function
  doctests  just/reference/sympy_doctests.py vs its real-SymPy reference run
  api       just/coverage/api_surface.py --json: conforming public names
Speed times the guard-listed tests that pass on both engines, each in fresh
per-file children of both engines, after a warm-up and with caches cleared,
as process CPU time (wall time is kept too). Speedup = SymPy CPU / bela CPU,
so above 1 means bela is faster; see just/coverage/_conformance_speed.py.

    just conformance --sample 10            # every measure, 10 timed tests per module
    just conformance                        # full run (all guard-listed tests timed)
    just conformance --reuse --compare      # re-report saved outputs vs the last record
    just conformance --skip speed --tests-from-guard   # quick correctness only
    just conformance --record               # append to docs/conformance/history.jsonl
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import datetime
import json
import os
import platform
import subprocess
import time

from just.coverage import _conformance_measures as measures
from just.coverage import _conformance_report as report
from just.coverage import _conformance_speed as speed

ROOT = speed.ROOT
HISTORY = ROOT / "docs" / "conformance" / "history.jsonl"
SPEED_SAVED = measures.OUT / "speed.json"


def git(*args: str) -> str:
    p = subprocess.run(
        ["git", *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
        encoding="utf-8",
    )
    return p.stdout.strip()


def load() -> list[float] | None:
    try:
        return [round(x, 2) for x in os.getloadavg()]
    except (AttributeError, OSError):
        return None  # Windows


def parse_args(argv=None):
    ap = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    ap.add_argument(
        "--skip", action="append", default=[], choices=(*report.MEASURES, "speed")
    )
    ap.add_argument(
        "--reuse", action="store_true", help="reuse saved tool outputs when present"
    )
    ap.add_argument(
        "--tests-from-guard",
        action="store_true",
        help="count the committed guard list instead of running the full suite",
    )
    ap.add_argument(
        "--sample", type=int, default=0, help="timed tests per module (0: all)"
    )
    ap.add_argument("--modules", nargs="+", help="time only these top-level modules")
    ap.add_argument("--seed", type=int, default=0, help="sampling seed")
    ap.add_argument(
        "--jobs", type=int, default=0, help="parallel files (default: fair share)"
    )
    ap.add_argument(
        "--min-time", type=float, default=0.05, help="CPU s to time each test for"
    )
    ap.add_argument(
        "--max-repeats", type=int, default=5, help="timed runs per test at most"
    )
    ap.add_argument("--test-timeout", type=int, default=300, help="seconds per test")
    ap.add_argument(
        "--file-timeout", type=int, default=1800, help="seconds per file child"
    )
    ap.add_argument(
        "--top", type=int, default=20, help="rows in the slowest-relative list"
    )
    ap.add_argument(
        "--min-ms", type=float, default=1.0, help="bela CPU ms to list a test"
    )
    ap.add_argument("--json", metavar="PATH", help="write full detail here")
    ap.add_argument(
        "--record", action="store_true", help=f"append to {HISTORY.relative_to(ROOT)}"
    )
    ap.add_argument(
        "--compare", action="store_true", help="show deltas vs the last record"
    )
    ap.add_argument("--history", type=Path, default=HISTORY, help=argparse.SUPPRESS)
    return ap.parse_args(argv)


def run_speed(args) -> dict:
    if args.reuse and SPEED_SAVED.exists():
        return json.loads(SPEED_SAVED.read_text(encoding="utf-8"))
    chosen = speed.select(speed.read_guard(), args.sample, args.modules, args.seed)
    before = load()
    result = speed.measure(chosen, args)
    result.update(sample=args.sample, load_before=before, load_after=load())
    SPEED_SAVED.parent.mkdir(parents=True, exist_ok=True)
    SPEED_SAVED.write_text(json.dumps(result, indent=1), encoding="utf-8")
    return result


def main(argv=None) -> None:
    args = parse_args(argv)
    if not speed.PY.exists():
        sys.exit(f"conformance: {speed.PY} missing; run `just build-ext` first")
    started = time.perf_counter()
    correctness, seconds = {}, {}
    steps = {
        "api": lambda: measures.measure_api(args.reuse),
        "doctests": lambda: measures.measure_doctests(args.reuse),
        "tests": lambda: measures.measure_tests(args.reuse, args.tests_from_guard),
    }
    for name, step in steps.items():
        if name not in args.skip:
            t = time.perf_counter()
            correctness[name] = step()
            seconds[name] = round(time.perf_counter() - t, 1)
    timing = None
    if "speed" not in args.skip:
        t = time.perf_counter()
        timing = run_speed(args)
        seconds["speed"] = round(time.perf_counter() - t, 1)
    rows = timing["tests"] if timing else []
    meta = {
        "date": datetime.datetime.now(datetime.UTC).isoformat(timespec="seconds"),
        "commit": git("rev-parse", "HEAD"),
        "dirty": bool(git("status", "--porcelain", "--untracked-files=no")),
        "sympy": measures.sympy_version(),
        "tests_source": "guard" if args.tests_from_guard else "suite",
        "speed_sample": timing.get("sample") if timing else None,
        "load": [timing.get("load_before"), timing.get("load_after")]
        if timing
        else load(),
        "cpus": os.cpu_count(),
        "platform": f"{platform.system()} {platform.machine()}",
        "seconds": seconds,
    }
    record = report.build_record(
        meta,
        correctness,
        speed.by_module(rows) if timing else {},
        speed.summarize(rows) if timing else None,
    )
    previous = report.last_record(args.history) if args.compare else None
    if args.compare:
        print(
            f"compared with {previous['date']} {previous['commit'][:10]}"
            if previous
            else "no history to compare with"
        )
    print("\n".join(report.table(record, previous)))
    print(
        "tests/doctests/API: % passing or conforming (doctests: of those passing on SymPy);"
        " speed: SymPy CPU / bela CPU, geometric mean / median (>1: bela faster)"
    )
    if timing:
        print(
            f"speed: {len(rows)} paired tests, {len(timing['excluded'])} excluded,"
            f" {timing['jobs']} jobs, load {timing.get('load_before')} -> {timing.get('load_after')}"
        )
        slow = speed.slowest(rows, args.top, args.min_ms / 1000)
        print(
            f"\ntop {len(slow)} slowest relative to SymPy (bela CPU >= {args.min_ms} ms):"
        )
        print("\n".join(report.slowest_lines(slow)))
    print(f"\nconformance: {time.perf_counter() - started:.0f}s ({seconds})")
    if args.json:
        detail = {"record": record, "speed": timing}
        Path(args.json).write_text(json.dumps(detail, indent=1), encoding="utf-8")
    if args.record:
        report.append_record(args.history, record)
        print(f"recorded in {args.history}")


if __name__ == "__main__":
    main()
