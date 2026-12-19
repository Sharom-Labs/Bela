# /// script
# requires-python = ">=3.12"
# ///
"""Fresh-process, whole-call scalar simplify measurements and stage profiles.

Run through `just slots`; children are sequential and use the existing native
pool. Generation and srepr serialization are outside the timed call.
"""

from __future__ import annotations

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
OUT = ROOT / "target" / "simplify-subexpr"
PYTHON = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def generate():
    import sympy_bela.sympy as s
    from sympy_bela._engine import set_num_threads, stats

    set_num_threads(1)
    cases = []

    def add(name, e):
        cases.append(
            {
                "name": name,
                "ops": int(s.count_ops(e)),
                "nodes": stats(e)["tree_nodes"],
                "srepr": s.srepr(e),
            }
        )

    # Kinetic energy of a planar serial chain: each link position depends on
    # all upstream angles. Generalized momenta retain realistic shared DAGs.
    for n in (3, 6):
        q = s.symbols(f"q0:{n}", real=True)
        u = s.symbols(f"u0:{n}", real=True)
        lengths = s.symbols(f"l0:{n}", positive=True)
        masses = s.symbols(f"m0:{n}", positive=True)
        energy = s.S.Zero
        for k in range(n):
            px = sum(lengths[j] * s.cos(sum(q[: j + 1])) for j in range(k + 1))
            py = sum(lengths[j] * s.sin(sum(q[: j + 1])) for j in range(k + 1))
            vx = sum(px.diff(q[j]) * u[j] for j in range(k + 1))
            vy = sum(py.diff(q[j]) * u[j] for j in range(k + 1))
            energy += masses[k] * (vx**2 + vy**2) / 2
        add(f"mechanics-{n}", energy.diff(u[0]))

    # Actual unsimplified Riemann components, not a matrix entry map.
    sys.path.insert(0, str(ROOT / "bench"))
    from kerr_parallel import components

    unique = {s.srepr(e): e for e in components(s) if e != 0}
    ranked = sorted(unique.values(), key=lambda e: int(s.count_ops(e)), reverse=True)
    for i in (0, len(ranked) // 2):
        add(f"kerr-{i}", ranked[i])

    # Bare rational functions provide a control for global polynomial work:
    # independent args cannot replace the cancellation of a whole quotient.
    for degree in (32, 64):
        z = s.Symbol("transfer_s", positive=True)
        p = sum((k + 1) * z**k for k in range(degree + 1))
        common = sum(z**k for k in range(13))
        add(
            f"rational-dense-{degree}",
            s.expand(p * common) / s.expand((z**2 + 2 * z + 3) * common),
        )

    # Dense univariate transfer-function blocks: common polynomial factors
    # embedded in independent logarithm arguments, as in log-magnitude sums.
    def transfer(function, name, n, degree=8):
        x = s.symbols(f"z0:{n}", positive=True)
        terms = []
        for j, z in enumerate(x):
            p = sum((k + j + 1) * z**k for k in range(degree + 1))
            common = sum(z**k for k in range(5))
            num = s.expand(p * common)
            den = s.expand((z + j + 2) * common)
            terms.append(function(num / den))
        add(name, s.Add(*terms))

    transfer(s.log, "rational-4", 4)
    for n in (1, 3, 4, 12):
        transfer(s.atan, f"phase-{n}", n)
    # Just below/above the conservative 64-node argument gate.
    for degree in (3, 4):
        transfer(s.atan, f"phase-4-degree-{degree}", 4, degree)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "cases.json").write_text(
        json.dumps(cases, indent=2), encoding="utf-8", newline="\n"
    )
    print(json.dumps([{k: v for k, v in c.items() if k != "srepr"} for c in cases]))


def child(args):
    if args.package:
        sys.path.insert(0, str(Path(args.package).resolve()))
    import sympy_bela as _native_root
    import sympy_bela.sympy as s
    from sympy_bela import _parallel
    from sympy_bela._engine import get_num_threads, set_num_threads
    from sympy_bela.sympy.core.cache import clear_cache

    case = next(
        c
        for c in json.loads(Path(args.cases).read_text(encoding="utf-8"))
        if c["name"] == args.child
    )
    requested = get_num_threads()
    set_num_threads(1)
    e = eval(case["srepr"], vars(s))
    assert not isinstance(e, s.MatrixBase)
    clear_cache()
    set_num_threads(requested)
    before = _parallel._par_regions_run()
    assert before == 0, "Timed call must include first-region startup"
    count = None
    if args.instructions:
        from bench_native_calls import instruction_counter

        count = instruction_counter()
    retired = count() if count else None
    wall, cpu = time.perf_counter(), time.process_time()
    result = s.simplify(e)
    wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
    retired = count() - retired if count else None
    text = s.srepr(result)
    print(
        json.dumps(
            {
                "case": args.child,
                "threads": get_num_threads(),
                "wall": wall,
                "cpu": cpu,
                "instructions": retired,
                "digest": hashlib.sha256(text.encode()).hexdigest(),
                "result": text,
                "type": type(result).__name__,
                "ops": case["ops"],
                "nodes": case.get("nodes"),
                "regions_before": before,
                "slots": os.environ.get("BELA_SLOTS"),
                "regions": _parallel._par_regions_run() - before,
                "package": _native_root.__file__,
                "native": str(Path(sys.modules["sympy_bela._sympy_bela"].__file__).resolve()),
                "nice": os.getpriority(os.PRIO_PROCESS, 0)
                if hasattr(os, "getpriority")
                else None,
                "load": os.getloadavg() if hasattr(os, "getloadavg") else None,
            }
        )
    )


def run(args):
    threads_requested = [int(t) for t in args.threads.split(",")]
    granted = int(os.environ.get("BELA_SLOTS", "0"))
    if granted < max(threads_requested):
        raise SystemExit(
            f"Need {max(threads_requested)} actual CPU slots; got {granted}"
        )
    cases = json.loads(Path(args.cases).read_text(encoding="utf-8"))
    if args.select:
        cases = [c for c in cases if c["name"] in args.select.split(",")]
    versions = [("feature", None)]
    if args.baseline:
        versions.insert(0, ("main", args.baseline))
    samples = []
    output = Path(args.output)
    output.mkdir(parents=True, exist_ok=True)
    (output / "grant.json").write_text(
        json.dumps(
            {
                "slots": granted,
                "threads": threads_requested,
                "seed": 0,
                "runs": args.runs,
            }
        ),
        encoding="utf-8",
        newline="\n",
    )
    for rep in range(args.runs):
        for c in cases:
            settings = [(v, p, t) for v, p in versions for t in threads_requested]
            if rep % 2:
                settings.reverse()
            for version, package, threads in settings:
                command = [
                    str(PYTHON),
                    str(Path(__file__).resolve()),
                    "--child",
                    c["name"],
                    "--cases",
                    str(Path(args.cases).resolve()),
                ]
                if package:
                    command += ["--package", str(Path(package).resolve())]
                if args.instructions:
                    command.append("--instructions")
                env = dict(os.environ, BELA_THREADS=str(threads), PYTHONHASHSEED="0")
                proc = subprocess.run(
                    command,
                    env=env,
                    text=True,
                    capture_output=True,
                    timeout=args.timeout,
                    check=True,
                    encoding="utf-8",
                )
                row = json.loads(proc.stdout.strip().splitlines()[-1])
                row["instrumented"] = "SIMPLIFY_STAGE" in proc.stderr
                assert row["threads"] == threads
                row.update(version=version, run=rep)
                samples.append(row)
                stem = f"{c['name']}-{version}-{threads}-{rep}"
                (output / f"{stem}.stderr").write_text(
                    proc.stderr, encoding="utf-8", newline="\n"
                )
                (output / "measurements.json").write_text(
                    json.dumps(samples, indent=2), encoding="utf-8", newline="\n"
                )
                print(
                    json.dumps({k: v for k, v in row.items() if k != "result"}),
                    flush=True,
                )
    for c in cases:
        rows = [r for r in samples if r["case"] == c["name"]]
        assert len({(r["result"], r["type"]) for r in rows}) == 1, c["name"]
        if set(threads_requested) != {1, 4}:
            continue
        med = {
            t: statistics.median(
                r["wall"]
                for r in rows
                if r["threads"] == t and r["version"] == "feature"
            )
            for t in (1, 4)
        }
        print(f"{c['name']}: {med[1]:.6f}s -> {med[4]:.6f}s = {med[1] / med[4]:.2f}x")
    print("PASS: full srepr strings and result classes agree")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--generate", action="store_true")
    p.add_argument("--child")
    p.add_argument("--package")
    p.add_argument("--baseline")
    p.add_argument("--cases", default=str(OUT / "cases.json"))
    p.add_argument("--output", default=str(OUT))
    p.add_argument("--runs", type=int, default=3)
    p.add_argument("--threads", default="1,4")
    p.add_argument("--timeout", type=float, default=300)
    p.add_argument("--select")
    p.add_argument(
        "--instructions",
        action="store_true",
        help="also record process instructions where available",
    )
    args = p.parse_args()
    if args.generate:
        generate()
    elif args.child:
        child(args)
    else:
        run(args)


if __name__ == "__main__":
    main()
