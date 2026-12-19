# /// script
# requires-python = ">=3.12"
# ///
"""Element-wise ``simplify`` of the Kerr Riemann components as one matrix,
at several thread counts (the experimental worker pool,
``docs/design/parallelism.md``).

The 96 raw Riemann components of ``examples/workloads/relativity.py --size
kerr`` are built once, put in a 96x1 Matrix, and ``simplify(M)`` is timed
in a fresh process per thread count and run (so no memo survives), with
the wall and CPU time and the load average before each run. Every run's
``srepr`` must be byte-identical.

    uv run --no-sync python bench/kerr_parallel.py [--threads 1,2,4] [--runs 3]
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


def components(sp):
    sys.path.insert(0, str(ROOT / "examples" / "workloads"))
    import relativity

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
    raw = []
    for a in range(n):
        for b in range(n):
            for c in range(n):
                for d in range(c + 1, n):
                    value = gamma[a][b][d].diff(x[c]) - gamma[a][b][c].diff(x[d])
                    value += sum(
                        gamma[a][c][e] * gamma[e][b][d]
                        - gamma[a][d][e] * gamma[e][b][c]
                        for e in range(n)
                    )
                    raw.append(value)
    return raw


def instructions():
    """Instructions retired by this process so far (macOS), or None."""
    if sys.platform != "darwin":
        return None
    import ctypes

    lib = ctypes.CDLL("/usr/lib/libproc.dylib")
    buf = ctypes.create_string_buffer(512)
    if lib.proc_pid_rusage(os.getpid(), 4, buf) != 0:
        return None
    return int.from_bytes(buf.raw[248:256], "little")


def child(threads: int) -> None:
    import sympy_bela.sympy as sp

    m = sp.Matrix(components(sp))
    try:
        from sympy_bela._engine import set_num_threads
    except ImportError:
        # A build without the pool (a baseline for the serial time).
        if threads != 1:
            raise
    else:
        set_num_threads(threads)
    ins = instructions()
    wall, cpu = time.perf_counter(), time.process_time()
    r = sp.simplify(m)
    wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
    if ins is not None:
        ins = instructions() - ins
    digest = hashlib.sha256(sp.srepr(r).encode()).hexdigest()[:16]
    print(
        json.dumps(
            {
                "threads": threads,
                "wall": wall,
                "cpu": cpu,
                "instr": ins,
                "srepr": digest,
            }
        )
    )


def load() -> str:
    try:
        return os.getloadavg().__repr__()
    except OSError:
        return "?"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--threads", default="1,2,4")
    p.add_argument("--runs", type=int, default=3)
    p.add_argument(
        "--python",
        default=sys.executable,
        help="the interpreter to run (another build's venv)",
    )
    p.add_argument("--child", type=int, help=argparse.SUPPRESS)
    a = p.parse_args()
    if a.child is not None:
        child(a.child)
        return
    counts = [int(t) for t in a.threads.split(",")]
    results: dict[int, list[dict]] = {t: [] for t in counts}
    for _ in range(a.runs):
        # Interleaved, so load changes hit every thread count alike.
        for t in counts:
            before = load()
            out = subprocess.run(
                [a.python, __file__, "--child", str(t)],
                capture_output=True,
                text=True,
                check=True,
                encoding="utf-8",
            ).stdout
            r = json.loads(out.strip().splitlines()[-1])
            r["load"] = before
            results[t].append(r)
            print(
                f"threads={t} wall={r['wall']:.2f}s cpu={r['cpu']:.2f}s "
                f"srepr={r['srepr']} load={before}",
                flush=True,
            )
    digests = {r["srepr"] for rs in results.values() for r in rs}
    base = min(r["wall"] for r in results[counts[0]])
    print()
    for t in counts:
        best = min(r["wall"] for r in results[t])
        cpu = min(r["cpu"] for r in results[t])
        print(
            f"threads={t}: best wall {best:.2f}s, cpu {cpu:.2f}s, speedup {base / best:.2f}x"
        )
    print("byte-identical:", len(digests) == 1, sorted(digests))


if __name__ == "__main__":
    main()
