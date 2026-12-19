# /// script
# requires-python = ">=3.12"
# ///
"""Everyday-workload benchmark: bela vs SymPy, fresh process per engine.

Cases live in bench/workloads/everyday.py. A child imports the engine,
defines the symbols, runs the case once (warm-up: imports, first-use tables),
then runs it L more times, each after `clear_cache()`. A calibration child
picks L per engine so the loops take about --target seconds of CPU. Reported
per case run (minimum over --reps):

* instructions retired, from (count with L loops - count with 0 loops) / L
  (macOS `/usr/bin/time -l`, Linux `perf stat`; omitted elsewhere); much
  steadier than time on a busy machine,
* CPU time per loop, measured in the child,
* whether `str(result)` matches between the engines.

    uv run --no-sync python just/benchmarks/bench_workloads.py [--reps 3] [--engines sympy_bela,sympy]
        [--category matrix] [CASE ...] [--json out.json]
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
from time import process_time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from workloads.everyday import CASES, SETUP

from just.benchmarks.sympy_ground import (
    check_ground_types,
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_module,
)


def child(engine: str, case: str, loops: str, target: float) -> None:
    if engine == "sympy":
        check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
    package = "sympy_bela.sympy" if engine == "sympy_bela" else engine
    ns: dict = {}
    exec(f"from {package} import *", ns)  # noqa: S102 - our own source
    exec(f"from {package}.core.cache import clear_cache as _clear_cache", ns)  # noqa: S102
    exec(SETUP, ns)  # noqa: S102
    code = compile("_clear_cache()\n" + CASES[case][1], case, "exec")
    exec(code, ns)  # noqa: S102 - warm-up
    out = str(ns["result"])
    done, cpu = 0, 0.0
    started = process_time()
    while (done < int(loops)) if loops != "auto" else (done == 0 or cpu < target):
        exec(code, ns)  # noqa: S102
        done += 1
        cpu = process_time() - started
    digest = hashlib.sha256(out.encode()).hexdigest()[:16]
    res = {
        "loops": done,
        "cpu": cpu / max(done, 1),
        "digest": digest,
        "text": out[:200],
    }
    print("RESULT " + json.dumps(res), flush=True)


def counter_prefix() -> tuple[list[str], str | None]:
    if sys.platform == "darwin" and Path("/usr/bin/time").exists():
        return ["/usr/bin/time", "-l"], r"(\d+)\s+instructions retired"
    if sys.platform.startswith("linux") and shutil.which("perf"):
        return [
            "perf",
            "stat",
            "-x",
            ",",
            "-e",
            "instructions:u",
        ], r"^(\d+),[^,]*,instructions"
    return [], None


def run_once(engine: str, case: str, loops: str, target: float, timeout: float) -> dict:
    prefix, pattern = counter_prefix()
    cmd = [
        *prefix,
        sys.executable,
        __file__,
        "--child",
        timing_module(engine),
        case,
        loops,
        str(target),
    ]
    env = timing_env(engine, dict(os.environ, PYTHONHASHSEED="0"))
    try:
        r = subprocess.run(
            cmd,
            check=False,
            capture_output=True,
            text=True,
            timeout=timeout,
            env=env,
            cwd=ROOT,
            encoding="utf-8",
        )
    except subprocess.TimeoutExpired:
        return {"error": f"timeout ({timeout:g} s)"}
    line = next((ln for ln in r.stdout.splitlines() if ln.startswith("RESULT ")), None)
    if r.returncode or line is None:
        tail = (r.stderr.strip().splitlines() or ["?"])[-1]
        return {"error": tail[:120]}
    res = json.loads(line[len("RESULT ") :])
    if pattern:
        m = re.search(pattern, r.stderr, re.MULTILINE)
        res["instructions"] = int(m.group(1)) if m else None
    return res


def measure(engine: str, case: str, reps: int, target: float, timeout: float) -> dict:
    cal = run_once(engine, case, "auto", target, timeout)
    if "error" in cal:
        return cal
    loops = cal["loops"]
    best = {
        "loops": loops,
        "cpu": cal["cpu"],
        "digest": cal["digest"],
        "text": cal["text"],
    }
    if counter_prefix()[1] is None:
        return best
    nets = []
    for _ in range(reps):
        full = run_once(engine, case, str(loops), target, timeout)
        zero = run_once(engine, case, "0", target, timeout)
        if (
            "error" in full
            or "error" in zero
            or not full.get("instructions")
            or not zero.get("instructions")
        ):
            continue
        best["cpu"] = min(best["cpu"], full["cpu"])
        nets.append((full["instructions"] - zero["instructions"]) / loops)
    best["instructions"] = min(nets) if nets else None
    best["all_instructions"] = nets
    return best


def fmt_instr(v) -> str:
    if v is None:
        return "—"
    return f"{v / 1e6:,.1f}M"


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("cases", nargs="*", help="case names (default: all)")
    ap.add_argument("--child", nargs=4, help=argparse.SUPPRESS)
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--engines", default="sympy_bela,sympy")
    ap.add_argument("--category", default=None)
    ap.add_argument(
        "--target", type=float, default=0.3, help="CPU seconds of loops per child"
    )
    ap.add_argument("--timeout", type=float, default=300.0)
    ap.add_argument("--json", type=Path, default=None, help="write raw results here")
    ap.add_argument("--list", action="store_true", help="list the cases and exit")
    a = ap.parse_args()
    if a.child:
        engine, case, loops, target = a.child
        child(engine, case, loops, float(target))
        return
    if a.list:
        for name, (cat, _) in CASES.items():
            print(f"{cat:10s} {name}")
        return
    names = a.cases or [n for n, (cat, _) in CASES.items() if a.category in (None, cat)]
    unknown = [n for n in names if n not in CASES]
    if unknown:
        ap.error(f"unknown cases: {', '.join(unknown)}")
    engines = timing_engines(a.engines.split(","))
    results: dict = {}
    cols = " | ".join(f"{e} instr | {e} cpu" for e in engines)
    print(f"| case | {cols} | SymPy/bela CPU (fastest completed) | match |")
    print("|---" * (2 + 2 * len(engines) + 1) + "|")
    for name in names:
        row = {e: measure(e, name, a.reps, a.target, a.timeout) for e in engines}
        results[name] = row
        cells = []
        for e in engines:
            r = row[e]
            if "error" in r:
                cells.append(f"error: {r['error']} | ")
            else:
                cells.append(
                    f"{fmt_instr(r.get('instructions'))} | {r['cpu'] * 1e3:,.2f} ms"
                )
        ratio = "—"
        best = fastest_sympy(row, "cpu")
        if best and row.get("sympy_bela", {}).get("cpu"):
            peer, data = best
            ratio = f"{data['cpu'] / row['sympy_bela']['cpu']:,.1f}x ({peer})"
        digests = {row[e].get("digest") for e in engines}
        match = "yes" if len(digests) == 1 and None not in digests else "NO"
        print(f"| {name} | {' | '.join(cells)} | {ratio} | {match} |", flush=True)
    if a.json:
        a.json.parent.mkdir(parents=True, exist_ok=True)
        a.json.write_text(json.dumps(results, indent=1), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
