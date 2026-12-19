# /// script
# requires-python = ">=3.12"
# ///
"""Phase-2 speedups (docs/design/parallelism.md §13): runs a release test
binary's `phase2_bench` at each thread count, interleaved, and prints the
best wall and CPU time of each case with the load average seen. Every
run's result hash must agree.

    uv run just/slots.py -n 4 -- uv run python bench/phase2/run.py <test-binary> [--rounds 3] [--threads 1,2,4] [--case substring]
"""

import argparse
import os
import re
import subprocess
import sys

LINE = re.compile(r"PHASE2 (.*) threads=(\d+) wall=([\d.]+) cpu=([\d.]+) hash=(\w+)")


def load() -> float:
    if sys.platform == "darwin":
        out = subprocess.run(
            ["sysctl", "-n", "vm.loadavg"],
            capture_output=True,
            text=True,
            check=True,
            encoding="utf-8",
        ).stdout
        return float(out.split()[1])
    return os.getloadavg()[0]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("binary")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--threads", default="1,2,4")
    ap.add_argument("--case", default="")
    a = ap.parse_args()
    best: dict[tuple[str, int], tuple[float, float]] = {}
    hashes: dict[str, set[str]] = {}
    loads = []
    for _ in range(a.rounds):
        for t in map(int, a.threads.split(",")):
            loads.append(load())
            env = dict(os.environ, BELA_THREADS=str(t), PHASE2_REPS="1")
            if a.case:
                env["PHASE2_CASE"] = a.case
            out = subprocess.run(
                [
                    a.binary,
                    "phase2_bench",
                    "--ignored",
                    "--nocapture",
                    "--test-threads",
                    "1",
                ],
                env=env,
                capture_output=True,
                text=True,
                check=True,
                encoding="utf-8",
            ).stdout
            for m in LINE.finditer(out):
                name, wall, cpu, h = m[1], float(m[3]), float(m[4]), m[5]
                w0, c0 = best.get((name, t), (1e9, 1e9))
                best[(name, t)] = (min(w0, wall), min(c0, cpu))
                hashes.setdefault(name, set()).add(h)
    print(f"load {min(loads):.1f}-{max(loads):.1f}")
    for name, seen in hashes.items():
        w1 = best[(name, 1)][0]
        cells = []
        for t in map(int, a.threads.split(",")):
            w, c = best[(name, t)]
            cells.append(
                f"{t}t {w * 1000:.1f} ms / {c * 1000:.1f} ms cpu (x{w1 / w:.2f})"
            )
        same = "identical" if len(seen) == 1 else f"DIFFERENT {seen}"
        print(f"{name}: " + " | ".join(cells) + f" [{same}]")


if __name__ == "__main__":
    main()
