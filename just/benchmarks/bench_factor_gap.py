# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Factorization A/B and both SymPy 1.14 backends, three fresh-process runs.

Run through just slots. Prepare a frozen --baseline package before rebuilding.
All four inputs are expanded Poly objects before the factor_list timer starts.
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

import bench_slower_than_sympy as common

ROOT = Path(__file__).resolve().parents[2]


def cases():
    inputs = [
        ("degree50", 50, "prod(x**k+k for k in range(1,10))*(x**5+11)", "x"),
        ("degree100", 100, "prod(x**k+2*k+1 for k in range(1,14))*(x**9-7)", "x"),
        (
            "degree200",
            200,
            "prod(x**(2*k)-k*x+1 for k in range(1,14))*(x**18+x+11)",
            "x",
        ),
        (
            "dense_bivariate4",
            4,
            "(x**2+y+1)**4*(x*y-2)**4*(x+y**2-3)",
            "x,y",
        ),
    ]
    return [
        {
            "id": name,
            "size": size,
            "setup": "x,y=symbols('x y')",
            "prep": f"p=Poly(expand({expr}),{gens})",
            "code": "result=factor_list(p)",
            "origin": "bench/bigint_univariate.py and bench/workloads/scaling.py; degree50 same product family",
        }
        for name, size, expr, gens in inputs
    ]


def run(args):
    out = Path(args.output).resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out / "manifest.json").write_text(
        json.dumps(cases(), indent=2), encoding="utf-8", newline="\n"
    )
    records = []
    for index, case in enumerate(cases()):
        for repeat in range(3):
            engines = args.engines.split(",")
            if (index + repeat) % 2:
                engines.reverse()
            for engine in engines:
                path = out / f"{case['id']}-{repeat}-{engine}.json"
                if path.exists() and not args.force:
                    records.append(json.loads(path.read_text(encoding="utf-8")))
                    continue
                cmd = [
                    sys.executable,
                    str(Path(__file__).resolve()),
                    "--child",
                    case["id"],
                    "--engine",
                    "sympy" if engine in ("flint", "python") else "sympy_bela",
                    "--ground-types",
                    "flint" if engine == "flint" else "python",
                ]
                if engine == "before":
                    cmd += ["--package", str(Path(args.baseline).resolve())]
                env = dict(
                    os.environ,
                    PYTHONHASHSEED="0",
                    OMP_NUM_THREADS="1",
                    OPENBLAS_NUM_THREADS="1",
                    MKL_NUM_THREADS="1",
                    RAYON_NUM_THREADS="1",
                    SYMPY_GROUND_TYPES="flint" if engine == "flint" else "python",
                )
                proc = subprocess.run(
                    cmd,
                    cwd=ROOT,
                    env=env,
                    text=True,
                    capture_output=True,
                    timeout=args.timeout,
                    check=True,
                    encoding="utf-8",
                )
                path.with_suffix(".stderr").write_text(
                    proc.stderr, encoding="utf-8", newline="\n"
                )
                assert not any(
                    tag in proc.stderr
                    for tag in ["FU_PROFILE", "SIMPLIFY_STAGE", "FACTOR_STAGE"]
                )
                lines = [
                    line[7:]
                    for line in proc.stdout.splitlines()
                    if line.startswith("RESULT ")
                ]
                assert len(lines) == 1
                row = json.loads(lines[0])
                row.update(case=case["id"], repeat=repeat, engine=engine)
                path.write_text(
                    json.dumps(row, indent=2), encoding="utf-8", newline="\n"
                )
                records.append(row)
                print(case["id"], repeat, engine, row["wall"], flush=True)
    summary = []
    for case in cases():
        result = {"case": case["id"]}
        for engine in args.engines.split(","):
            samples = sorted(
                (
                    r
                    for r in records
                    if r["case"] == case["id"] and r["engine"] == engine
                ),
                key=lambda r: r["repeat"],
            )
            assert len(samples) == 3 and all(r["status"] == "ok" for r in samples)
            result[engine] = {
                "wall": [r["wall"] for r in samples],
                "cpu": [r["cpu"] for r in samples],
            }
            result[engine].update(
                median=statistics.median(result[engine]["wall"]),
                median_cpu=statistics.median(result[engine]["cpu"]),
            )
        if "before" in result and "after" in result:
            before = [
                r
                for r in records
                if r["case"] == case["id"] and r["engine"] == "before"
            ]
            for b in before:
                a = next(
                    r
                    for r in records
                    if r["case"] == case["id"]
                    and r["engine"] == "after"
                    and r["repeat"] == b["repeat"]
                )
                for key in ["type", "str", "srepr"]:
                    assert b[key] == a[key], (case["id"], key)
            result.update(
                byte_identical=True,
                native_speedup=result["before"]["median"] / result["after"]["median"],
            )
        summary.append(result)
    (out / "summary.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8", newline="\n"
    )


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--baseline")
    ap.add_argument("--output", default="target/factor-gap/measurements")
    ap.add_argument("--engines", default="before,after,flint,python")
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--timeout", type=float, default=300)
    ap.add_argument("--child")
    ap.add_argument("--engine", choices=["sympy_bela", "sympy"])
    ap.add_argument("--package")
    ap.add_argument("--ground-types", choices=["flint", "python"], default="flint")
    args = ap.parse_args()
    if args.child:
        common.cases = cases
        common.child(args)
    else:
        if "before" in args.engines.split(",") and not args.baseline:
            ap.error("--baseline is required for before measurements")
        run(args)


if __name__ == "__main__":
    main()
