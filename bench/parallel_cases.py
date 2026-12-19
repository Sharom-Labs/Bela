# /// script
# requires-python = ">=3.12"
# ///
"""Phase-1 parallel call sites at several thread counts
(``docs/design/parallelism.md``): wall and CPU time, best of N, each run in a
fresh process, the thread counts interleaved, with the load average before
each run. Every run's result must be byte-identical.

Cases: ``relativity`` and ``kane`` (the workload scripts, timed whole),
``diff``, ``subs`` and ``evalf`` (one call on a big symbolic matrix).
``bench/kerr_parallel.py`` times the Kerr Riemann ``simplify(Matrix)``.

    uv run --no-sync python bench/parallel_cases.py [--cases diff,subs] [--threads 1,2,4] [--runs 3]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from just.runtime.portable import run_cpu  # noqa: E402

WORKLOADS = {
    "relativity": ["relativity.py", "--size", "kerr"],
    "kane": ["kane_pendulum.py", "--size", "5"],
}
CALLS = ("diff", "subs", "evalf")


def big_matrix(sp):
    """A 12x12 matrix of expanded polynomials times functions (about
    170k nodes), the kind of entries a Jacobian or a substitution meets."""
    x, y, z, w = sp.symbols("x y z w")
    out = []
    for k in range(144):
        p = sp.expand((x + y + z + w + k) ** 6)
        out.append(p * sp.sin(k * x) + sp.exp(y / (k + 1)) * z)
    return sp.Matrix(12, 12, out), (x, y, z, w)


def call_child(case: str, threads: int) -> None:
    import sympy_bela.sympy as sp
    from sympy_bela._engine import set_num_threads

    m, (x, y, z, w) = big_matrix(sp)
    set_num_threads(threads)
    wall, cpu = time.perf_counter(), time.process_time()
    if case == "diff":
        r = m.diff(x)
    elif case == "subs":
        r = m.subs({x: y + 1, z: sp.Rational(1, 3)})
    else:
        r = m.subs({x: sp.Rational(1, 7), y: 2, z: 3, w: 5}).evalf(30)
    wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
    digest = hashlib.sha256(sp.srepr(r).encode()).hexdigest()[:16]
    print(json.dumps({"wall": wall, "cpu": cpu, "digest": digest}))


def run_workload(case: str, threads: int, python: str) -> dict:
    script, *args = WORKLOADS[case]
    env = dict(os.environ, BELA_THREADS=str(threads))
    wall = time.perf_counter()
    completed, cpu = run_cpu(
        [
            python,
            str(ROOT / "examples" / "workloads" / script),
            "--backend",
            "sympy_bela",
            *args,
            "--json",
        ],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    out = completed.stdout
    wall = time.perf_counter() - wall
    rec = json.loads(out.strip().splitlines()[-1])
    return {
        "wall": rec["total_s"],
        "process_wall": wall,
        "cpu": cpu,
        "digest": rec["fingerprint"],
    }


def run_call(case: str, threads: int, python: str) -> dict:
    out = subprocess.run(
        [python, __file__, "--child", case, str(threads)],
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    ).stdout
    return json.loads(out.strip().splitlines()[-1])


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--cases", default="relativity,kane,diff,subs,evalf")
    p.add_argument("--threads", default="1,2,4")
    p.add_argument("--runs", type=int, default=3)
    p.add_argument("--python", default=sys.executable)
    p.add_argument("--child", nargs=2, help=argparse.SUPPRESS)
    a = p.parse_args()
    if a.child:
        call_child(a.child[0], int(a.child[1]))
        return
    counts = [int(t) for t in a.threads.split(",")]
    for case in a.cases.split(","):
        results: dict[int, list[dict]] = {t: [] for t in counts}
        for _ in range(a.runs):
            for t in counts:
                load = os.getloadavg()[0]
                run = run_workload if case in WORKLOADS else run_call
                r = run(case, t, a.python)
                r["load"] = load
                results[t].append(r)
                print(
                    f"{case} threads={t} wall={r['wall']:.2f}s cpu={r['cpu']:.2f}s "
                    f"digest={r['digest']} load={load:.1f}",
                    flush=True,
                )
        digests = {r["digest"] for rs in results.values() for r in rs}
        base = min(r["wall"] for r in results[counts[0]])
        for t in counts:
            best = min(r["wall"] for r in results[t])
            cpu = min(r["cpu"] for r in results[t])
            print(
                f"{case} threads={t}: best wall {best:.2f}s, cpu {cpu:.2f}s, speedup {base / best:.2f}x"
            )
        print(f"{case} byte-identical: {len(digests) == 1}", flush=True)


if __name__ == "__main__":
    main()
