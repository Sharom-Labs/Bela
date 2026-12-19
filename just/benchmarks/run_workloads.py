# /// script
# requires-python = ">=3.12"
# ///
"""Run the real-world workloads (examples/workloads/) on SymPy and on bela
and compare: wall time, speed-up, and whether the results print identically.

    uv run just/benchmarks/run_workloads.py                    # all, default sizes
    uv run just/benchmarks/run_workloads.py stencil --size 12  # one workload at a size
    uv run just/benchmarks/run_workloads.py --timeout 600      # per-run cap in seconds
    uv run just/benchmarks/run_workloads.py qiskit_params --qiskit   # also Qiskit's own engine
    uv run just/benchmarks/run_workloads.py qiskit_params --size 4 --qiskit --repeat 100
    uv run just/benchmarks/run_workloads.py kane_pendulum --repeat 10 --sympy-repeat 1

--repeat N runs every backend N times (fresh processes, interleaved so load
changes hit all backends alike) and reports each phase's minimum (the best
estimate of the cost itself: other load only adds time) and median, and saves
every run to target/workloads/<name>-<size>-<time>.json.

--qiskit also runs `qiskit_params` on Qiskit's Rust-backed ParameterExpression
(Qiskit is fetched into uv's cache with `uv run --with qiskit`; it is not a
project dependency) and checks the bound numbers agree with SymPy's.

Each run is a fresh process. Times are single runs of the workload's own
phases (imports excluded), so treat them as rough on a busy machine.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import subprocess
import time

from just.benchmarks.sympy_ground import (
    SYMPY_ENGINES,
    fastest_sympy,
    timing_env,
    timing_module,
)

ROOT = Path(__file__).resolve().parents[2]
DIR = ROOT / "examples" / "workloads"
PY = (
    ROOT / ".venv" / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
)
# Sizes where SymPy takes seconds to minutes (Kerr: several minutes).
DEFAULTS = {
    "torch_shapes": "50",
    "kane_pendulum": "6",
    "relativity": "kerr",
    "stencil": "16",
    "qiskit_params": "8",
}


def run(name: str, backend: str, size: str, timeout: float) -> dict | None:
    script = [
        str(DIR / f"{name}.py"),
        "--backend",
        timing_module(backend),
        "--size",
        size,
        "--json",
    ]
    # Qiskit is not a project dependency: overlay it for this run only.
    python = (
        ["uv", "run", "--no-sync", "--with", "qiskit", "python"]
        if backend == "qiskit"
        else [str(PY)]
    )
    if backend in SYMPY_ENGINES:
        python += [
            "-c",
            (
                "import os, runpy, sys; from just.benchmarks.sympy_ground import check_ground_types; "
                "check_ground_types(os.environ['SYMPY_GROUND_TYPES']); sys.argv.pop(0); "
                "sys.path.insert(0, os.path.dirname(sys.argv[0])); runpy.run_path(sys.argv[0], run_name='__main__')"
            ),
        ]
    try:
        out = subprocess.run(
            python + script,
            cwd=ROOT,
            env=timing_env(backend),
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
            encoding="utf-8",
        )
    except subprocess.TimeoutExpired:
        return {"total_s": None, "fingerprint": None, "error": f"over {timeout:g} s"}
    if out.returncode:
        return {
            "total_s": None,
            "fingerprint": None,
            "error": out.stderr.strip()[-300:],
        }
    return json.loads(out.stdout.strip().splitlines()[-1])


def quantiles(xs: list[float]) -> tuple[float, float, float]:
    xs = sorted(xs)

    def q(f):
        i = f * (len(xs) - 1)
        lo, hi = int(i), min(int(i) + 1, len(xs) - 1)
        return xs[lo] + (xs[hi] - xs[lo]) * (i - lo)

    return q(0.25), q(0.5), q(0.75)


def ms(x: float) -> str:
    return f"{x * 1000:9.2f}"


def repeated(
    name: str,
    size: str,
    backends: list[str],
    n: int,
    timeout: float,
    counts: dict[str, int] | None = None,
) -> int:
    counts = {b: (counts or {}).get(b, n) for b in backends}
    runs: dict[str, list[dict]] = {b: [] for b in backends}
    for i in range(max(counts.values())):
        for b in backends:  # interleaved: load changes hit every backend
            if i >= counts[b]:
                continue
            r = run(name, b, size, timeout)
            if r.get("total_s") is None:
                print(f"{name} {b} run {i + 1}: {r.get('error')}")
                return 1
            runs[b].append(r)
    out = ROOT / "target" / "workloads"
    out.mkdir(parents=True, exist_ok=True)
    raw = out / f"{name}-{size}-{time.strftime('%Y%m%d-%H%M%S')}.json"
    raw.write_text(json.dumps(runs, indent=1), encoding="utf-8", newline="\n")
    runs_text = ", ".join(f"{b} {counts[b]}" for b in backends)
    print(f"{name}, size {size}: runs {runs_text}; milliseconds ({raw})")
    phases = list(
        dict.fromkeys(p for b in backends for r in runs[b] for p in r["phases_s"])
    )
    header = "".join(f"{b:>30}" for b in backends)
    print(f"{'phase':<24}{header}")
    print(f"{'':<24}" + "".join(f"{'min / median':>30}" for _ in backends))
    medians: dict[str, dict[str, float]] = {b: {} for b in backends}
    minimums: dict[str, dict[str, float]] = {b: {} for b in backends}
    for phase in [*phases, "total"]:
        cells = []
        for b in backends:
            key = (
                (lambda r: r["total_s"])
                if phase == "total"
                else (lambda r, ph=phase: r["phases_s"].get(ph))
            )
            xs = [key(r) for r in runs[b] if key(r) is not None]
            if not xs:
                cells.append(f"{'—':>30}")
                continue
            mid = quantiles(xs)[1]
            medians[b][phase] = mid
            minimums[b][phase] = min(xs)
            cells.append(f"{ms(min(xs)).strip()} / {ms(mid).strip()}".rjust(30))
        print(f"{phase:<24}" + "".join(cells))
    base = "sympy_bela"
    for b in backends:
        if b == base:
            continue
        shared = [ph for ph in medians[b] if ph in medians[base] and ph != "total"]
        for label, table in (("minimums", minimums), ("medians", medians)):
            mine = sum(table[base][ph] for ph in shared)
            theirs = sum(table[b][ph] for ph in shared)
            print(
                f"{b} time / sympy_bela time, {label}, on the phases both run "
                f"({', '.join(shared)}): {theirs / mine:.2f}"
            )
    if best := fastest_sympy(medians, "total"):
        peer, data = best
        print(
            f"{data['total'] / medians['sympy_bela']['total']:.2f}× bela speedup versus {peer} (median total)"
        )
    for key in ("fingerprint", "values"):
        seen = {b: {r.get(key) for r in runs[b]} for b in backends}
        if all(None in v for v in seen.values()):
            continue
        stable = all(len(v) == 1 for v in seen.values())
        print(
            f"{key}: {'stable' if stable else 'VARIES'} per backend; "
            + ", ".join(f"{b} {next(iter(v))}" for b, v in seen.items())
        )
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument(
        "names", nargs="*", help=f"workloads (default all: {', '.join(DEFAULTS)})"
    )
    p.add_argument(
        "--size", help="size for every named workload (default per workload)"
    )
    p.add_argument("--timeout", type=float, default=900, help="per-run cap, seconds")
    p.add_argument(
        "--qiskit",
        action="store_true",
        help="also run qiskit_params on Qiskit's own ParameterExpression",
    )
    p.add_argument(
        "--repeat", type=int, default=1, help="runs per backend; reports medians"
    )
    p.add_argument(
        "--sympy-repeat",
        type=int,
        help="runs for SymPy alone (its spread is about 1%%; default --repeat)",
    )
    args = p.parse_args()
    names = args.names or list(DEFAULTS)
    unknown = sorted(set(names) - set(DEFAULTS))
    if unknown:
        sys.exit(f"unknown workload(s): {', '.join(unknown)}")
    if args.repeat > 1:
        code = 0
        for name in names:
            backends = [*SYMPY_ENGINES, "sympy_bela"]
            if args.qiskit and name == "qiskit_params":
                backends.append("qiskit")
            size = args.size or DEFAULTS[name]
            counts = (
                dict.fromkeys(SYMPY_ENGINES, args.sympy_repeat)
                if args.sympy_repeat
                else None
            )
            code |= repeated(name, size, backends, args.repeat, args.timeout, counts)
        return code
    failed = False
    print(
        f"{'workload':<16} {'size':<20} {'Python':>10} {'FLINT':>10} {'bela':>10} {'speed-up':>9}  same"
    )
    for name in names:
        size = args.size or DEFAULTS[name]
        peers = {e: run(name, e, size, args.timeout) for e in SYMPY_ENGINES}
        sympy_bela = run(name, "sympy_bela", size, args.timeout)
        best = fastest_sympy(peers, "total_s")
        peer, sympy = best or ("—", {})
        a, b = sympy.get("total_s"), sympy_bela["total_s"]
        ratio = f"{a / b:8.1f}x" if a and b else "      —"
        comparable = [r["fingerprint"] for r in peers.values() if r["fingerprint"]]
        same = (
            "?"
            if not comparable or not sympy_bela["fingerprint"]
            else ("yes" if all(v == sympy_bela["fingerprint"] for v in comparable) else "NO")
        )
        failed |= same == "NO" or "error" in sympy_bela
        fmt = lambda s, r: f"{s:9.2f}s" if s else f"{r.get('error', '—')[:10]:>10}"
        times = " ".join(fmt(r["total_s"], r) for r in peers.values())
        print(f"{name:<16} {size:<20} {times} {fmt(b, sympy_bela)} {ratio}  {same} ({peer})")
        for label, r in (*peers.items(), ("bela", sympy_bela)):
            if "error" in r and not r["error"].startswith("over"):
                print(f"  {label} error: {r['error']}")
        if args.qiskit and name == "qiskit_params":
            qiskit = run(name, "qiskit", size, args.timeout)
            q = qiskit["total_s"]
            if q is None:
                print(f"  Qiskit: {qiskit.get('error')}")
            else:
                agree = qiskit.get("values") == sympy.get("values")
                vs = f"bela/Qiskit time {b / q:.2f}" if b else ""
                print(
                    f"  Qiskit (no simplify, no text round trip): {q:.2f}s; "
                    f"{vs}; same numbers: {'yes' if agree else 'NO'}"
                )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
