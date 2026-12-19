# /// script
# requires-python = ">=3.12"
# ///
"""The Riemann-tensor components of the Kerr metric as individual
``simplify`` cases, to time and profile SymPy on each one.

``examples/workloads/relativity.py --size kerr`` takes bela about 17 s and
SymPy over an hour, nearly all of it in ``simplify`` of the 96 Riemann
components. This tool isolates those calls:

    uv run --no-sync python bench/kerr_simplify.py generate
        # bela builds the 96 raw (unsimplified) components, drops zero ones
        # and those equal to another up to sign, and writes the distinct
        # cases with their size and bela's simplify time to
        # target/kerr-simplify/cases.json
    uv run --no-sync python bench/kerr_simplify.py list
    uv run --no-sync python bench/kerr_simplify.py time [CASE ...] [--timeout S] [--backend sympy|sympy_bela]
        # each case simplified in a fresh process, cheapest first by default
    uv run --no-sync python bench/kerr_simplify.py profile CASE [--sample] [--timeout S]
        # where SymPy's time goes inside simplify for one case

While a case runs, `kill -USR1 <pid>` (the child's pid: `pgrep -f "simplify(expr)"`
does not work, use `pgrep -fl kerr` or `ps`) prints its current stack to
stderr without stopping it, so a stuck case can be inspected live.

The cases are stored as ``srepr`` text, so SymPy simplifies exactly the
expression bela built (the two construct identical expressions).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "kerr-simplify"
CASES = OUT / "cases.json"
PY = sys.executable


def generate() -> None:
    sys.path.insert(0, str(ROOT / "examples" / "workloads"))
    import relativity
    import sympy_bela.sympy as sp

    g, x = relativity.metric(sp, "kerr")
    n = 4
    ginv = sp.simplify(g.inv())
    gamma = [
        [
            [
                sp.simplify(
                    sum(
                        ginv[a, d]
                        * (g[d, b].diff(x[c]) + g[d, c].diff(x[b]) - g[b, c].diff(x[d]))
                        for d in range(n)
                    )
                    / 2
                )
                for c in range(n)
            ]
            for b in range(n)
        ]
        for a in range(n)
    ]
    cases, seen = [], {}
    for a in range(n):
        for b in range(n):
            for c in range(n):
                for d in range(c + 1, n):
                    raw = gamma[a][b][d].diff(x[c]) - gamma[a][b][c].diff(x[d])
                    raw += sum(
                        gamma[a][c][e] * gamma[e][b][d]
                        - gamma[a][d][e] * gamma[e][b][c]
                        for e in range(n)
                    )
                    name = f"R^{a}_{b}{c}{d}"
                    if raw == 0:
                        continue
                    key = sp.srepr(raw)
                    neg = sp.srepr(-raw)
                    if key in seen or neg in seen:
                        seen.get(key, seen.get(neg))["same_as"].append(name)
                        continue
                    t0 = time.perf_counter()
                    simplified = sp.simplify(raw)
                    seconds = time.perf_counter() - t0
                    case = {
                        "case": len(cases),
                        "component": name,
                        "same_as": [],
                        "ops": int(sp.count_ops(raw)),
                        "bela_s": round(seconds, 4),
                        "simplified": str(simplified),
                        "simplified_ops": int(sp.count_ops(simplified)),
                        "srepr": key,
                    }
                    seen[key] = case
                    cases.append(case)
    OUT.mkdir(parents=True, exist_ok=True)
    CASES.write_text(json.dumps(cases, indent=1), encoding="utf-8", newline="\n")
    zero = sum(1 for c in cases if c["simplified"] == "0")
    print(
        f"{len(cases)} distinct nonzero raw components "
        f"({zero} simplify to 0) -> {CASES.relative_to(ROOT)}"
    )


def load() -> list[dict]:
    if not CASES.exists():
        sys.exit("no cases yet: run `bench/kerr_simplify.py generate` first")
    return json.loads(CASES.read_text(encoding="utf-8"))


def list_cases() -> None:
    print(
        f"{'case':>4} {'component':<10} {'ops':>5} {'sympy_bela s':>8}  result  (same up to sign)"
    )
    for c in sorted(load(), key=lambda c: c["bela_s"]):
        result = (
            c["simplified"]
            if len(c["simplified"]) < 40
            else f"{c['simplified_ops']} ops"
        )
        print(
            f"{c['case']:>4} {c['component']:<10} {c['ops']:>5} {c['bela_s']:8.3f}  "
            f"{result}  {', '.join(c['same_as'])}"
        )


CHILD = """
import faulthandler, json, signal, sys, time
if hasattr(signal, "SIGUSR1"):
    faulthandler.register(signal.SIGUSR1, all_threads=True)  # kill -USR1 <pid>: stack
lib = __import__(sys.argv[1])
case = json.load(open(sys.argv[2]))[int(sys.argv[3])]
from {lib} import *
expr = eval(case["srepr"], vars(lib))
t0 = time.perf_counter()
out = lib.simplify(expr)
print(json.dumps({{"s": time.perf_counter() - t0, "result": str(out)}}))
"""


def run_one(case: dict, backend: str, timeout: float) -> dict:
    code = CHILD.format(lib=backend)
    try:
        p = subprocess.run(
            [PY, "-c", code, backend, str(CASES), str(case["case"])],
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
            encoding="utf-8",
        )
    except subprocess.TimeoutExpired:
        return {"s": None, "error": f"over {timeout:g} s"}
    if p.returncode:
        return {"s": None, "error": p.stderr.strip()[-300:]}
    return json.loads(p.stdout.strip().splitlines()[-1])


def time_cases(ids: list[int], backend: str, timeout: float) -> None:
    cases = load()
    chosen = (
        [cases[i] for i in ids] if ids else sorted(cases, key=lambda c: c["bela_s"])
    )
    print(
        f"{'case':>4} {'component':<10} {'ops':>5} {'sympy_bela s':>8} {backend + ' s':>10} {'ratio':>7}  same result"
    )
    for c in chosen:
        r = run_one(c, backend, timeout)
        if r["s"] is None:
            print(
                f"{c['case']:>4} {c['component']:<10} {c['ops']:>5} {c['bela_s']:8.3f} {r['error']:>10}"
            )
            continue
        ratio = r["s"] / c["bela_s"] if c["bela_s"] else float("nan")
        same = "yes" if r["result"] == c["simplified"] else "NO"
        print(
            f"{c['case']:>4} {c['component']:<10} {c['ops']:>5} {c['bela_s']:8.3f} "
            f"{r['s']:10.3f} {ratio:7.0f}  {same}",
            flush=True,
        )


PROFILE = """
import cProfile, json, pstats, sys, io
import sympy
case = json.load(open(sys.argv[1]))[int(sys.argv[2])]
expr = eval(case["srepr"], vars(sympy))
p = cProfile.Profile(); p.enable(); sympy.simplify(expr); p.disable()
s = pstats.Stats(p)
total = sum(v[3] for k, v in s.stats.items() if k[2] == "simplify" and k[0].endswith("simplify/simplify.py"))
print(f"simplify total (cumulative): {total:.2f} s")
names = ("trigsimp", "futrig", "factor", "cancel", "together", "powsimp", "radsimp",
         "factor_terms", "nsimplify", "combsimp", "hyperexpand", "exptrigsimp", "gcd",
         "dmp_zz_wang", "dmp_mul", "_futrig", "TR10i", "TR2i", "fu", "expand")
rows = {}
for (f, line, fn), v in s.stats.items():
    if fn in names and "sympy" in f:
        rows[(fn, f.split("sympy/")[-1])] = rows.get((fn, f.split("sympy/")[-1]), 0) + v[3]
print("cumulative time by step (steps nest, so they overlap):")
for (fn, f), t in sorted(rows.items(), key=lambda kv: -kv[1])[:14]:
    print(f"  {t:8.2f} s  {fn:<14} {f}")
out = io.StringIO(); pstats.Stats(p, stream=out).sort_stats("tottime").print_stats(10)
print("most own time:"); print("\\n".join(out.getvalue().splitlines()[-14:]))
"""


SAMPLE = """
import json, sys
import sympy
from pyinstrument import Profiler
case = json.load(open(sys.argv[1]))[int(sys.argv[2])]
expr = eval(case["srepr"], vars(sympy))
profiler = Profiler(interval=0.001)
profiler.start(); sympy.simplify(expr); profiler.stop()
print(profiler.output_text(unicode=True, color=False, show_all=False))
"""


def profile(case_id: int, timeout: float, sample: bool = False) -> None:
    case = load()[case_id]
    print(
        f"case {case_id} {case['component']}: {case['ops']} ops; bela {case['bela_s']} s"
    )
    # --sample: pyinstrument's sampling profiler (low overhead, call tree;
    # overlaid with `uv run --with`, not a project dependency).
    command = (
        ["uv", "run", "--no-sync", "--with", "pyinstrument", "python", "-c", SAMPLE]
        if sample
        else [PY, "-c", PROFILE]
    )
    try:
        subprocess.run(
            [*command, str(CASES), str(case_id)], cwd=ROOT, timeout=timeout, check=False
        )
    except subprocess.TimeoutExpired:
        print(f"profile stopped after {timeout:g} s")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("generate")
    sub.add_parser("list")
    t = sub.add_parser("time")
    t.add_argument("cases", nargs="*", type=int)
    t.add_argument("--timeout", type=float, default=300)
    t.add_argument("--backend", choices=("sympy", "sympy_bela"), default="sympy")
    pr = sub.add_parser("profile")
    pr.add_argument("case", type=int)
    pr.add_argument("--timeout", type=float, default=900)
    pr.add_argument(
        "--sample",
        action="store_true",
        help="sampling profiler (pyinstrument): low overhead, shows the call tree",
    )
    args = p.parse_args()
    if args.cmd == "generate":
        generate()
    elif args.cmd == "list":
        list_cases()
    elif args.cmd == "time":
        time_cases(args.cases, args.backend, args.timeout)
    else:
        profile(args.case, args.timeout, args.sample)


if __name__ == "__main__":
    main()
