# /// script
# requires-python = ">=3.12"
# ///
"""Scaling benchmark: how bela and SymPy cost grows with problem size.

Cases live in bench/workloads/scaling.py. For each case and engine, one child
process imports the engine, runs the smallest size once (warm-up), then runs
the sizes in ascending order, each after ``clear_cache()``. A size that takes
under --min-time CPU seconds is repeated (up to 5 times) and the minimum
kept. The parent kills the child as soon as one size exceeds --budget seconds
of wall time; that size and all larger ones count as "over budget" for that
engine. Where both engines finish a size, ``srepr(result)`` must match.

Per case it reports the fitted growth exponent (least squares of log time
against log n over points taking at least --fit-floor seconds), the
crossover (smallest size from which bela stays faster), and the speedup at
the largest size both finish (plus a lower bound where only bela finished).
With --sympy-budget (say 30 s, run sparingly) SymPy gets a longer budget, and
the "SymPy timed out" column shows the first size SymPy did not finish in it
next to bela' time there: where bela makes impractical jobs practical.

    uv run --no-sync python just/benchmarks/bench_scaling.py [CASE ...] [--family matrix]
        [--engines sympy_bela,sympy] [--budget 10] [--sympy-budget 30]
        [--json out.json] [--md out.md]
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
import math
import os
import queue
import subprocess
import threading
import time
from time import process_time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from workloads.scaling import CASES, SETUP

from just.benchmarks.sympy_ground import (
    check_ground_types,
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_ground,
    timing_module,
)


def _digest(ns: dict) -> tuple[str, str]:
    res = ns["result"]
    try:
        text = ns["srepr"](res)
    except Exception:  # noqa: BLE001 - fall back to str for non-Basic results
        text = str(res)
    return hashlib.sha256(text.encode()).hexdigest()[:16], text[:160]


def child(engine: str, case: str, sizes: str, min_time: float) -> None:
    if engine == "sympy":
        check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
    ns: dict = {}
    package = "sympy_bela.sympy" if engine == "sympy_bela" else engine
    exec(f"from {package} import *", ns)  # noqa: S102 - our own source
    exec(f"from {package}.core.cache import clear_cache as _clear_cache", ns)  # noqa: S102
    exec(SETUP, ns)  # noqa: S102
    src = CASES[case][2]
    prep_src, _, timed_src = src.rpartition("#timed\n")
    prep = compile(prep_src or "pass", case + ":prep", "exec")
    timed = compile(timed_src, case, "exec")
    ns["n"] = CASES[case][1][0]
    exec(prep, ns)  # noqa: S102 - warm-up
    exec(timed, ns)  # noqa: S102
    for n in (int(s) for s in sizes.split(",")):
        best = math.inf
        total = 0.0
        for _ in range(5):
            ns["_clear_cache"]()
            ns["n"] = n
            exec(prep, ns)  # noqa: S102
            started = process_time()
            exec(timed, ns)  # noqa: S102
            took = process_time() - started
            best = min(best, took)
            total += took
            if total >= min_time:
                break
        digest, text = _digest(ns)
        line = {"n": n, "t": best, "digest": digest, "text": text}
        print("RESULT " + json.dumps(line), flush=True)


def run_engine(engine: str, case: str, budget: float, min_time: float) -> dict:
    sizes = CASES[case][1]
    cmd = [
        sys.executable,
        __file__,
        "--child",
        timing_module(engine),
        case,
        ",".join(map(str, sizes)),
        str(min_time),
    ]
    env = timing_env(engine, dict(os.environ, PYTHONHASHSEED="0"))
    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
        cwd=ROOT,
        encoding="utf-8",
    )
    lines: queue.Queue = queue.Queue()

    def reader() -> None:
        for ln in proc.stdout:  # type: ignore[union-attr]
            if ln.startswith("RESULT "):
                lines.put(json.loads(ln[len("RESULT ") :]))
        lines.put(None)

    threading.Thread(target=reader, daemon=True).start()
    points: list[dict] = []
    status = "done"
    # The first deadline also covers import and warm-up.
    deadline = time.monotonic() + budget + 30
    while len(points) < len(sizes):
        try:
            item = lines.get(timeout=max(0.0, deadline - time.monotonic()))
        except queue.Empty:
            status = f"over budget at n={sizes[len(points)]}"
            proc.kill()
            break
        if item is None:
            err = (proc.stderr.read().strip().splitlines() or ["?"])[-1]  # type: ignore[union-attr]
            status = f"error at n={sizes[len(points)]}: {err[:100]}"
            break
        points.append(item)
        deadline = time.monotonic() + budget
    proc.wait()
    return {"points": points, "status": status}


def fit_exponent(points: list[dict], floor: float) -> float | None:
    pts = [(math.log(p["n"]), math.log(p["t"])) for p in points if p["t"] >= floor]
    if len(pts) < 2:
        return None
    mx = sum(p[0] for p in pts) / len(pts)
    my = sum(p[1] for p in pts) / len(pts)
    den = sum((p[0] - mx) ** 2 for p in pts)
    if den == 0:
        return None
    return sum((p[0] - mx) * (p[1] - my) for p in pts) / den


def summarize(case: str, row: dict, sympy_budget: float, floor: float) -> dict:
    out: dict = {"case": case, "family": CASES[case][0], "exp_family": CASES[case][3]}
    peers = {engine: r for engine, r in row.items() if timing_ground(engine)}
    if peers:
        points_by_size: dict[int, dict] = {}
        for engine, run in peers.items():
            for point in run["points"]:
                points_by_size.setdefault(point["n"], {})[engine] = point
        best = []
        for _, candidates in sorted(points_by_size.items()):
            if winner := fastest_sympy(candidates, "t"):
                engine, point = winner
                best.append(point | {"backend": engine})
        # A timeout is a valid lower bound only when no peer failed for a
        # different reason (for example, because FLINT is not installed).
        errors = [
            r["status"] for r in peers.values() if r["status"].startswith("error")
        ]
        status = (
            "; ".join(errors)
            if errors
            else max(peers.values(), key=lambda r: len(r["points"]))["status"]
        )
        row = {k: v for k, v in row.items() if k not in peers} | {
            "sympy": {"points": best, "status": status}
        }
    by = {e: {p["n"]: p for p in r["points"]} for e, r in row.items()}
    for e, r in row.items():
        out[f"{e}_max"] = r["points"][-1]["n"] if r["points"] else None
        out[f"{e}_exp"] = fit_exponent(r["points"], floor)
        out[f"{e}_status"] = r["status"]
    if set(row) != {"sympy_bela", "sympy"}:
        return out
    common = sorted(set(by["sympy_bela"]) & set(by["sympy"]))
    out["mismatch"] = [
        n for n in common if by["sympy_bela"][n]["digest"] != by["sympy"][n]["digest"]
    ]
    ratios = [(n, by["sympy"][n]["t"] / max(by["sympy_bela"][n]["t"], 1e-9)) for n in common]
    cross = None
    for i, (n, _) in enumerate(ratios):
        if all(r > 1 for _, r in ratios[i:]):
            cross = n
            break
    out["crossover"] = cross
    out["first_n"] = common[0] if common else None
    if ratios:
        out["speedup_n"], out["speedup"] = ratios[-1]
        out["fastest_sympy"] = by["sympy"][out["speedup_n"]].get("backend", "sympy")
    beyond = [n for n in by["sympy_bela"] if n not in by["sympy"]]
    if beyond and row["sympy"]["status"].startswith("over budget"):
        n = max(beyond)
        out["bound_n"] = n
        out["bound"] = sympy_budget / max(by["sympy_bela"][n]["t"], 1e-9)
    if row["sympy"]["status"].startswith("over budget"):
        n = CASES[case][1][len(row["sympy"]["points"])]
        if n in by["sympy_bela"]:
            out["timeout_n"], out["timeout_bela"] = n, by["sympy_bela"][n]["t"]
    return out


def fmt_exp(v) -> str:
    return "—" if v is None else f"{v:.2f}"


def fmt_t(v) -> str:
    if v >= 1:
        return f"{v:.2f} s"
    if v >= 1e-3:
        return f"{v * 1e3:.1f} ms"
    return f"{v * 1e6:.0f} µs"


def table(summaries: list[dict], sympy_budget: float) -> str:
    rows = [
        (
            "| case | family | sizes (n) | SymPy max n | bela max n | SymPy exp | bela exp | crossover | speedup @ largest common n | beyond SymPy "
            f"| SymPy timed out ({sympy_budget:g} s): bela there | match |"
        ),
        "|---|---|---|---:|---:|---:|---:|---|---:|---:|---:|---|",
    ]
    for s in summaries:
        sizes = CASES[s["case"]][1]
        mark = "*" if s["exp_family"] else ""
        cross = "—"
        if s.get("crossover") is not None:
            cross = (
                "all n" if s["crossover"] == s["first_n"] else f"n ≥ {s['crossover']}"
            )
        elif s.get("speedup") is not None:
            cross = "never"
        sp = (
            f"{s['speedup']:,.1f}x (n={s['speedup_n']}, {s['fastest_sympy']})"
            if s.get("speedup") is not None
            else "—"
        )
        bound = f"> {s['bound']:,.0f}x (n={s['bound_n']})" if s.get("bound") else "—"
        timeout = (
            f"n={s['timeout_n']}: {fmt_t(s['timeout_bela'])}"
            if s.get("timeout_n") is not None
            else "—"
        )
        match = "yes" if not s.get("mismatch") else f"NO at n={s['mismatch']}"
        if s.get("bela_status", "done") != "done" and "error" in s["bela_status"]:
            match += f"; bela {s['bela_status']}"
        if s.get("sympy_status", "done") != "done" and "error" in s["sympy_status"]:
            match += f"; SymPy {s['sympy_status']}"
        rows.append(
            f"| {s['case']} | {s['family']} | {sizes[0]}–{sizes[-1]} | {s.get('sympy_max') or '—'} "
            f"| {s.get('bela_max') or '—'} | {fmt_exp(s.get('sympy_exp'))}{mark} "
            f"| {fmt_exp(s.get('bela_exp'))}{mark} | {cross} | {sp} | {bound} | {timeout} | {match} |"
        )
    return "\n".join(rows)


def detail(results: dict) -> str:
    out = []
    for case, row in results.items():
        engines = list(row)
        sizes = CASES[case][1]
        by = {e: {p["n"]: p["t"] for p in row[e]["points"]} for e in engines}
        cells = []
        for n in sizes:
            vals = [fmt_t(by[e][n]) if n in by[e] else "over" for e in engines]
            if all(v == "over" for v in vals):
                break
            cells.append(f"n={n}: " + " / ".join(vals))
        out.append(f"- **{case}** ({' / '.join(engines)}): " + "; ".join(cells))
    return "\n".join(out)


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("cases", nargs="*", help="case names (default: all)")
    ap.add_argument("--child", nargs=4, help=argparse.SUPPRESS)
    ap.add_argument("--engines", default="sympy_bela,sympy")
    ap.add_argument("--family", default=None)
    ap.add_argument(
        "--budget", type=float, default=10.0, help="wall seconds per size per engine"
    )
    ap.add_argument(
        "--sympy-budget",
        type=float,
        default=None,
        help="a longer budget for SymPy (default: --budget)",
    )
    ap.add_argument(
        "--min-time",
        type=float,
        default=0.2,
        help="repeat sizes faster than this (CPU s), keep the minimum",
    )
    ap.add_argument(
        "--fit-floor",
        type=float,
        default=2e-3,
        help="ignore sizes faster than this when fitting exponents",
    )
    ap.add_argument("--json", type=Path, default=None, help="write raw results here")
    ap.add_argument(
        "--md", type=Path, default=None, help="write a markdown report here"
    )
    ap.add_argument("--list", action="store_true", help="list the cases and exit")
    a = ap.parse_args()
    if a.child:
        engine, case, sizes, min_time = a.child
        child(engine, case, sizes, float(min_time))
        return
    if a.list:
        for name, (fam, sizes, _, _) in CASES.items():
            print(f"{fam:10s} {name:34s} {sizes}")
        return
    names = a.cases or [n for n, v in CASES.items() if a.family in (None, v[0])]
    unknown = [n for n in names if n not in CASES]
    if unknown:
        ap.error(f"unknown cases: {', '.join(unknown)}")
    engines = timing_engines(a.engines.split(","))
    sympy_budget = a.sympy_budget or a.budget
    results: dict = {}
    summaries = []
    for name in names:
        row = {
            e: run_engine(
                e, name, sympy_budget if timing_ground(e) else a.budget, a.min_time
            )
            for e in engines
        }
        results[name] = row
        s = summarize(name, row, sympy_budget, a.fit_floor)
        summaries.append(s)
        print(table([s], sympy_budget).splitlines()[-1], flush=True)
        print("    " + detail({name: row})[2:], flush=True)
    report = table(summaries, sympy_budget)
    print()
    print(report)
    if a.json:
        a.json.write_text(
            json.dumps(results, indent=1) + "\n", encoding="utf-8", newline="\n"
        )
    if a.md:
        a.md.write_text(
            report + "\n\n### Times per size\n\n" + detail(results) + "\n",
            encoding="utf-8",
            newline="\n",
        )


if __name__ == "__main__":
    main()
