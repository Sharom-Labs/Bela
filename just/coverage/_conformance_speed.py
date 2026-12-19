"""Speed half of just/coverage/conformance.py: SymPy vs bela CPU time per test.

The tests timed are the guard list (tests bela passes); a test only counts
when it also passes under real SymPy and both timed runs succeed. Each file
runs in two fresh children, one per engine, back to back on the same CPU
slot (the order alternates by file), timed by _conformance_speed_child.py.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import math
import os
import random
import statistics
import subprocess
import time
import zlib
from concurrent.futures import ThreadPoolExecutor

import slots

from just.benchmarks.sympy_ground import (
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_module,
)

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
CHILD = (
    Path(__file__).resolve().parents[2] / "just/coverage/_conformance_speed_child.py"
)
GUARD = ROOT / "tests" / "py" / "sympy_suite_passing.txt"
FLOOR = 1e-6  # seconds: process_time resolution guard for ratios


def module_of(rel: str) -> str:
    """``core/tests/test_arit.py`` -> ``core``."""
    return rel.split("/", 1)[0]


def read_guard(path: Path = GUARD) -> list[tuple[str, str]]:
    pairs = []
    for line in path.read_text(encoding="utf-8").split():
        rel, _, name = line.partition("::")
        pairs.append((rel, name))
    return sorted(set(pairs))


def select(
    pairs: list[tuple[str, str]],
    sample: int = 0,
    modules: list[str] | None = None,
    seed: int = 0,
) -> dict[str, list[str]]:
    """{file: [test, ...]}: every pair, or ``sample`` per module (seeded)."""
    by_module: dict[str, list[tuple[str, str]]] = {}
    for rel, name in sorted(set(pairs)):
        if not modules or module_of(rel) in modules:
            by_module.setdefault(module_of(rel), []).append((rel, name))
    chosen: dict[str, list[str]] = {}
    for module, items in sorted(by_module.items()):
        if sample and len(items) > sample:
            items = sorted(random.Random(f"{seed}:{module}").sample(items, sample))
        for rel, name in items:
            chosen.setdefault(rel, []).append(name)
    return chosen


def parse_child(stdout: str) -> tuple[dict, dict]:
    """({test: {"cpu": [...], "wall": [...]}}, {test: outcome})."""
    speed, results = {}, {}
    for line in stdout.splitlines():
        if line.startswith("SPEED "):
            row = json.loads(line[len("SPEED ") :])
            speed[row.pop("test")] = row
        elif line.startswith("RESULTS "):
            results = json.loads(line[len("RESULTS ") :])
    return speed, results


def combine(rel: str, names: list[str], runs: dict) -> tuple[list, list]:
    """Paired rows with the fastest passing SymPy timing, and exclusions."""
    rows, excluded = [], []
    for name in names:
        reasons = []
        row = {"file": rel, "test": name, "module": module_of(rel)}
        for engine, (speed, results) in runs.items():
            outcome = results.get(name, "not run (child crashed or timed out)")
            if outcome == "pass" and name not in speed:
                outcome = "passed but not timed"
            if outcome != "pass":
                reasons.append(f"{engine}: {outcome}"[:200])
                continue
            t = speed[name]
            row[engine] = {
                "cpu": min(t["cpu"]),
                "wall": min(t["wall"]),
                "repeats": len(t["cpu"]),
            }
        if winner := fastest_sympy(row, "cpu"):
            row["fastest_sympy"], row["sympy"] = winner
        if "sympy_bela" not in row or "sympy" not in row:
            excluded.append({"file": rel, "test": name, "reason": "; ".join(reasons)})
            continue
        if reasons:
            row["unpaired"] = reasons
        row["speedup"] = max(row["sympy"]["cpu"], FLOOR) / max(
            row["sympy_bela"]["cpu"], FLOOR
        )
        rows.append(row)
    return rows, excluded


def geomean(values: list[float]) -> float | None:
    return math.exp(statistics.fmean(map(math.log, values))) if values else None


def summarize(rows: list[dict]) -> dict:
    """Speedup statistics (SymPy CPU / bela CPU; >1 means bela is faster)."""
    speedups = [r["speedup"] for r in rows]
    sympy = sum(r["sympy"]["cpu"] for r in rows)
    sympy_bela = sum(r["sympy_bela"]["cpu"] for r in rows)
    return {
        "n": len(rows),
        "median": statistics.median(speedups) if speedups else None,
        "geomean": geomean(speedups),
        "total": sympy / sympy_bela if sympy_bela > 0 else None,
        "slower": sum(s < 1 for s in speedups),
        "sympy_cpu": sympy,
        "bela_cpu": sympy_bela,
    }


def by_module(rows: list[dict]) -> dict[str, dict]:
    groups: dict[str, list] = {}
    for r in rows:
        groups.setdefault(r["module"], []).append(r)
    return {m: summarize(g) for m, g in sorted(groups.items())}


def slowest(rows: list[dict], top: int = 20, min_cpu: float = 0.001) -> list[dict]:
    """Tests where bela is slowest relative to SymPy (taking >= min_cpu)."""
    pool = [r for r in rows if r["sympy_bela"]["cpu"] >= min_cpu and r["speedup"] < 1]
    return sorted(pool, key=lambda r: (r["speedup"], r["file"], r["test"]))[:top]


def child_command(engine: str, rel: str, names: list[str], opts) -> list[str]:
    return [
        str(PY),
        str(CHILD),
        "--engine",
        timing_module(engine),
        "--min-time",
        str(opts.min_time),
        "--max-repeats",
        str(opts.max_repeats),
        "--timeout",
        str(opts.test_timeout),
        rel,
        *names,
    ]


def run_engine(engine: str, rel: str, names: list[str], opts) -> tuple[dict, dict]:
    env = timing_env(engine, slots.limit_threads(dict(os.environ, PYTHONHASHSEED="0")))
    env.pop("VIRTUAL_ENV", None)
    try:
        p = slots.run(
            child_command(engine, rel, names, opts),
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            timeout=opts.file_timeout,
        )
        return parse_child(p.stdout)
    except subprocess.TimeoutExpired as e:
        out = e.stdout or ""
        return parse_child(out.decode() if isinstance(out, bytes) else out)


def run_file(rel: str, names: list[str], opts) -> tuple[list, list]:
    order = timing_engines(("sympy", "sympy_bela"))
    if zlib.crc32(rel.encode()) % 2:
        order = tuple(reversed(order))
    runs = {engine: run_engine(engine, rel, names, opts) for engine in order}
    return combine(rel, names, runs)


def file_order(chosen: dict[str, list[str]]) -> list[str]:
    """Longest files first (guard timing history when present)."""
    try:
        history = json.loads(
            (ROOT / "target" / "suite_times.json").read_text(encoding="utf-8")
        )
    except (OSError, ValueError):
        history = {}

    def cost(rel):
        times = history.get(rel) if isinstance(history, dict) else None
        if isinstance(times, dict):
            return sum(
                t for n, t in times.items() if n in chosen[rel] and isinstance(t, float)
            )
        return len(chosen[rel]) * 0.01

    return sorted(chosen, key=lambda rel: (-cost(rel), rel))


def measure(chosen: dict[str, list[str]], opts) -> dict:
    """Run every file on both engines within this command's CPU slots."""
    rows, excluded = [], []
    files = file_order(chosen)
    started = time.perf_counter()
    done = 0
    with (
        slots.allot(opts.jobs or None, "conformance speed") as jobs,
        ThreadPoolExecutor(max_workers=jobs) as pool,
    ):
        futures = [pool.submit(run_file, rel, chosen[rel], opts) for rel in files]
        for future in futures:
            r, x = future.result()
            rows += r
            excluded += x
            done += 1
            print(
                f"\rspeed: {done}/{len(files)} files, {len(rows)} tests paired",
                end="",
                file=sys.stderr,
                flush=True,
            )
    print(file=sys.stderr)
    rows.sort(key=lambda r: (r["file"], r["test"]))
    return {
        "jobs": jobs,
        "seconds": time.perf_counter() - started,
        "tests": rows,
        "excluded": excluded,
    }
