"""Paired instruction counts: ABBA/BAAB per item on the loaded machine.

Retired instructions are the metric; they move little under contention, but
a run whose IPC falls below IPC_FLOOR of the best IPC that engine reached on
the item (an efficiency-core or preemption outlier) is rerun. The A/A noise
floor is the median |ln(first/second)| between an engine's two runs.

Wall time is reported only for runs taken while the machine was quiet (no
merge gate, 1-minute load under MAX_LOAD, no cargo or rustc process); other
wall times are recorded as "contended, not reported".
"""

from __future__ import annotations

import json
import math
import os
import statistics
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Lock

import _pool
from _items import OUT, argv_for

IPC_FLOOR = 0.85
IPC_MIN_INSTRUCTIONS = 50_000_000
MAX_LOAD = 3.0
RERUNS = 2


def quiet():
    if _pool.gate_busy():
        return False
    try:
        if os.getloadavg()[0] >= MAX_LOAD:
            return False
    except OSError:
        return False
    if sys.platform == "win32":
        return False
    for name in ("cargo", "rustc"):
        probe = subprocess.run(["pgrep", "-x", name], capture_output=True, text=True)
        if probe.stdout.strip():
            return False
    return True


def one_run(ident, engine, timeout, scratch: Path):
    out = scratch / f"{abs(hash((ident, engine, os.urandom(4))))}.json"
    calm_before = quiet()
    record = _pool.run_job(argv_for(ident, engine, out), timeout, out)
    record["quiet"] = calm_before and quiet()
    return record


def low_ipc(runs):
    rated = [r for r in runs if r.get("ipc") and (r.get("instructions") or 0) >= IPC_MIN_INSTRUCTIONS]
    if len(rated) < 2:
        return []
    best = max(r["ipc"] for r in rated)
    return [i for i, r in enumerate(runs) if r in rated and r["ipc"] < IPC_FLOOR * best]


def pair_item(number, ident, timeout, scratch):
    order = ["sympy", "sympy_bela", "sympy_bela", "sympy"]
    if number % 2:
        order = ["sympy_bela", "sympy", "sympy", "sympy_bela"]
    runs = {"sympy": [], "sympy_bela": []}
    for engine in order:
        runs[engine].append(one_run(ident, engine, timeout, scratch))
    reruns = 0
    for engine in runs:
        for _ in range(RERUNS):
            bad = low_ipc(runs[engine])
            if not bad:
                break
            for index in bad:
                runs[engine][index] = one_run(ident, engine, timeout, scratch)
                reruns += 1
    commits = {r["bela_source_commit"] for batch in runs.values() for r in batch}
    if len(commits) != 1:
        raise SystemExit("The bela environment changed during a paired measurement; run it again.")
    result = {"id": ident, "order": order, "reruns": reruns, "runs": runs,
              "bela_source_commit": commits.pop()}
    ok = all(r.get("instructions") and r.get("status") not in ("timeout", "crash")
             for e in runs.values() for r in e)
    if ok:
        mean = {e: statistics.fmean(r["instructions"] for r in runs[e]) for e in runs}
        result["ratio_instructions"] = mean["sympy"] / mean["sympy_bela"]
        result["aa_ln"] = {e: abs(math.log(runs[e][0]["instructions"] / runs[e][1]["instructions"]))
                           for e in runs}
        result["sympy_instructions"], result["bela_instructions"] = mean["sympy"], mean["sympy_bela"]
        if all(r.get("quiet") for e in runs.values() for r in e):
            wall = {e: statistics.median(r["wall_ns"] for r in runs[e]) / 1e9 for e in runs}
            result["wall"] = {"sympy_s": wall["sympy"], "bela_s": wall["sympy_bela"],
                              "ratio": wall["sympy"] / wall["sympy_bela"]}
        else:
            result["wall"] = "contended, not reported"
    return result


def paired(ids, *, timeouts, workers=2, niceness=0):
    if niceness and hasattr(os, "nice"):
        os.nice(niceness)
    path = OUT / "paired/runs.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    commit = _pool._env.require_checkout(_pool.ENV_PYTHON)["source_commit"]
    done = {row["id"] for row in latest(path) if row.get("bela_source_commit") == commit}
    todo = [(n, i) for n, i in enumerate(ids) if i not in done]
    scratch = Path(tempfile.mkdtemp(prefix="slow-review-paired-"))
    lock = Lock()

    def work(job):
        number, ident = job
        _pool.wait_for_quiet(lambda m: print(m, file=sys.stderr, flush=True))
        result = pair_item(number, ident, timeouts.get(ident, 120.0), scratch)
        with lock:
            with path.open("a", encoding="utf-8") as stream:
                stream.write(json.dumps(result, sort_keys=True) + "\n")
            print(f"paired {ident}: {result.get('ratio_instructions')}", file=sys.stderr, flush=True)

    with ThreadPoolExecutor(max_workers=workers) as pool:
        list(pool.map(work, todo))
    summarize()


def latest(path):
    rows = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line:
                row = json.loads(line)
                rows[row["id"]] = row
    return list(rows.values())


def summarize():
    rows = latest(OUT / "paired/runs.jsonl")
    good = [r for r in rows if "ratio_instructions" in r]
    ratios = [r["ratio_instructions"] for r in good]
    summary = {
        "items": len(rows),
        "bela_builds": _pool._env.provenance(r.get("bela_source_commit") for r in rows),
        "measured": len(good),
        "reruns_low_ipc": sum(r["reruns"] for r in rows),
        "aa_floor_median_abs_ln": {
            e: statistics.median(r["aa_ln"][e] for r in good) if good else None
            for e in ("sympy", "sympy_bela")
        },
        "instructions_total": {
            "sympy": sum(r["sympy_instructions"] for r in good),
            "sympy_bela": sum(r["bela_instructions"] for r in good),
        },
        "geomean_ratio": math.exp(statistics.fmean(math.log(x) for x in ratios)) if ratios else None,
        "median_ratio": statistics.median(ratios) if ratios else None,
        "wall_reported": sum(isinstance(r.get("wall"), dict) for r in good),
    }
    t = summary["instructions_total"]
    summary["total_ratio"] = t["sympy"] / t["sympy_bela"] if t["sympy_bela"] else None
    (OUT / "paired/summary.json").write_text(json.dumps(summary, indent=1) + "\n", "utf-8")
    return summary
