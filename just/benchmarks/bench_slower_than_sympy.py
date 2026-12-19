# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Three-run cold wall-time survey of the existing corpora.

Run through `just slots -n 1 -- ...`; children are sequential, single-threaded,
with imports, cache clearing and explicit #timed preparation outside the timer.
Full results (not normalized digests) are retained for subsequent native A/B.
On macOS, --instructions also counts instructions within the timed body.
"""

from __future__ import annotations

import argparse
import cProfile
import hashlib
import importlib
import json
import os
import pstats
import statistics
import subprocess
import sys
import time
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "bench")]
from workloads import everyday, scaling

from just.benchmarks.sympy_ground import (
    GROUND_TYPES,
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_ground,
    timing_module,
)


def cases():
    out = []
    for name, (family, sizes, source, exponential) in scaling.CASES.items():
        # The middle published size, not a cheaper redefined workload.
        n = sizes[len(sizes) // 2]
        prep, _, code = source.rpartition("#timed\n")
        out.append(
            {
                "id": f"scaling:{name}:{n}",
                "family": family,
                "origin": "bench/workloads/scaling.py",
                "size": n,
                "setup": scaling.SETUP + f"\nn = {n}\n",
                "prep": prep,
                "code": code,
            }
        )
    for name, (family, code) in everyday.CASES.items():
        out.append(
            {
                "id": f"everyday:{name}",
                "family": family,
                "origin": "bench/workloads/everyday.py",
                "size": "published",
                "setup": everyday.SETUP,
                "prep": "",
                "code": code,
            }
        )
    # Scale retained operands of existing call-budget operations, not the
    # number of repetitions of a tiny call. Do not add budget labels.
    budget = [
        (
            "M.lll()",
            "matrix",
            24,
            "M = Matrix(24, 24, lambda i,j: (3000+i if i==j else ((i*31+j*17)%101)-50))",
            "M.lll()",
        ),
        (
            "M.lll_transform()",
            "matrix",
            24,
            "M = Matrix(24, 24, lambda i,j: (3000+i if i==j else ((i*31+j*17)%101)-50))",
            "M.lll_transform()",
        ),
        (
            "M.tolist()",
            "matrix",
            128,
            "M = Matrix(128,128,lambda i,j: Rational(i+1,j+1))",
            "M.tolist()",
        ),
        (
            "M.add(M)",
            "matrix",
            64,
            "M = Matrix(64,64,lambda i,j: Rational(i+1,j+1))",
            "M.add(M)",
        ),
        (
            "dup_mul(f,g,ZZ)",
            "polys",
            256,
            "from {engine}.polys.densearith import dup_mul\nf=[(1<<128)+i*i+3 for i in range(256)]\ng=[(1<<127)-i*3 for i in range(256)]",
            "dup_mul(f,g,ZZ)",
        ),
        (
            "gf_factor(f,5,ZZ)",
            "polys",
            128,
            "from {engine}.polys.galoistools import gf_factor\nf=[1]+[(i*i+3*i+1)%5 for i in range(127)]+[1]",
            "gf_factor(f,5,ZZ)",
        ),
        (
            "e.subs({x:2,y:3})",
            "tree",
            16,
            "e=expand((x+y+z+1)**16)",
            "e.subs({x:2,y:3})",
        ),
        ("e.count_ops()", "tree", 24, "e=expand((x+y+z+1)**24)", "e.count_ops()"),
        (
            "R.fateman_poly_F_1()",
            "polys",
            4,
            "from {engine}.polys.rings import ring\nR,*gens=ring('x0,x1,x2,x3',ZZ)",
            "R.fateman_poly_F_1()",
        ),
    ]
    for name, family, n, prep, expr in budget:
        out.append(
            {
                "id": f"budget:{name}:{n}",
                "family": family,
                "size": n,
                "origin": "just/benchmarks/bench_native_calls.py (scaled operands)",
                "setup": everyday.SETUP,
                "prep": prep,
                "code": "result = " + expr,
            }
        )
    for name, prep, expr in [
        ("factorial(20000)", "", "factorial(20000)"),
        ("factorial(100000)", "", "factorial(100000)"),
        ("isprime(2**4423-1)", "", "isprime(2**4423-1)"),
        ("isprime(2**9689-1)", "", "isprime(2**9689-1)"),
        ("nextprime(10**500)", "", "nextprime(10**500)"),
        ("nextprime(2**256)", "", "nextprime(2**256)"),
        ("isprime(10**2000+4561)", "", "isprime(10**2000+4561)"),
        ("isprime(10**300+331)", "", "isprime(10**300+331)"),
        (
            "factor_list deg200",
            "p=Poly(prod(x**(2*k)-k*x+1 for k in range(1,14))*(x**18+x+11),x)",
            "factor_list(p)",
        ),
        (
            "factor_list deg100",
            "p=Poly(prod(x**k+2*k+1 for k in range(1,14))*(x**9-7),x)",
            "factor_list(p)",
        ),
        ("factorint 24-digit", "", "factorint(1000000000039 * 100000000003)"),
    ]:
        out.append(
            {
                "id": "bigint:" + name,
                "family": "ntheory/polys",
                "size": name,
                "origin": "bench/bigint_univariate.py",
                "setup": everyday.SETUP,
                "prep": prep,
                "code": "result = " + expr,
            }
        )
    # Time operations on already constructed polys, not expansion or parsing.
    for degree in (32, 128, 256):
        setup = everyday.SETUP + f"\nn = {degree}\n"
        prep = (
            "from random import Random\n"
            "rng = Random(481)\n"
            "def poly(degree):\n"
            "    return Poly([1] + [rng.randrange(-2**31, 2**31) "
            "for _ in range(degree)], x, domain='ZZ')\n"
            "g, a, b = poly(n//4), poly(n), poly(n-1)\n"
        )
        for op in ("gcd", "resultant"):
            operands = "p, q = g*a, g*b\n" if op == "gcd" else "p, q = a, b\n"
            out.append(
                {
                    "id": f"poly:zz_{op}:{degree}",
                    "family": op,
                    "origin": "dense ZZ, seed 481",
                    "size": degree,
                    "setup": setup,
                    "prep": prep + operands,
                    "code": f"result = p.{op}(q)",
                }
            )
    for joints in (6, 11):
        out.append(
            {
                "id": f"kinematic:jacobian_cse:{joints}",
                "family": "kinematic",
                "origin": "bench/workloads/kinematic_chain.py",
                "size": joints,
                "setup": "from workloads import backends, kinematic_chain",
                "prep": "inputs, outputs = kinematic_chain.build(backends.ALL['{engine}'](), "
                f"{joints})",
                "code": "result = cse(list(Matrix(outputs).jacobian(inputs)))",
            }
        )
    core = [
        (
            "gf_degree(1024 coefficients)",
            "from {engine}.polys.galoistools import gf_degree",
            "gf_degree(f)",
        ),
        (
            "gf_LC(1024 coefficients)",
            "from {engine}.polys.galoistools import gf_LC",
            "gf_LC(f,ZZ)",
        ),
        (
            "gf_TC(1024 coefficients)",
            "from {engine}.polys.galoistools import gf_TC",
            "gf_TC(f,ZZ)",
        ),
        (
            "dup_degree(1024 coefficients)",
            "from {engine}.polys.densebasic import dup_degree",
            "dup_degree(f)",
        ),
        (
            "monomial_lcm(1024 powers)",
            "from {engine}.polys.monomials import monomial_lcm",
            "monomial_lcm(p,p)",
        ),
        (
            "monomial_mul(1024 powers)",
            "from {engine}.polys.monomials import monomial_mul",
            "monomial_mul(p,p)",
        ),
        (
            "_nT(500,250)",
            "from {engine}.functions.combinatorial.numbers import _nT",
            "_nT(500,250)",
        ),
    ]
    for name, prep, expr in core:
        out.append(
            {
                "id": "core:" + name,
                "family": "core/polys",
                "size": name,
                "origin": "just/benchmarks/bench_core.py",
                "setup": everyday.SETUP,
                "prep": prep + "\nf=list(range(1,1025))\np=(1,)*1024",
                "code": "result = " + expr,
            }
        )
    out.append(
        {
            "id": "poly:factor_homogeneous_cyclotomic:120",
            "family": "factor",
            "origin": "issue #34",
            "size": 120,
            "setup": everyday.SETUP,
            "prep": "p = Poly(x**120 - y**120, x, y, domain='ZZ')",
            "code": "result = p.factor_list()",
        }
    )
    for name, size in (("kane_pendulum", "5"), ("relativity", "kerr")):
        out.append(
            {
                "id": f"parallel:{name}:{size}",
                "family": "application",
                "origin": "bench/parallel_cases.py",
                "size": size,
                "setup": "import contextlib, io, json, runpy, sys\n"
                f"sys.path.insert(0, {str(ROOT / 'examples' / 'workloads')!r})",
                "prep": f"path = {str(ROOT / 'examples' / 'workloads' / (name + '.py'))!r}\n"
                f"sys.argv = [path, '--backend', '{{engine}}', '--size', {size!r}, '--json']\n"
                "captured = io.StringIO()",
                "code": "with contextlib.redirect_stdout(captured):\n"
                "    runpy.run_path(path, run_name='__main__')\n"
                "result = json.loads(captured.getvalue().splitlines()[-1])['fingerprint']",
            }
        )
    for name, (family, sizes, source, _) in scaling.CASES.items():
        if family not in {"factor", "gcd"}:
            continue
        largest = sizes[-1]
        prep, _, code = source.rpartition("#timed\n")
        out.append(
            {
                "id": f"large:{name}:{largest}",
                "family": family,
                "origin": "bench/workloads/scaling.py",
                "size": largest,
                "setup": scaling.SETUP + f"\nn = {largest}\n",
                "prep": prep,
                "code": code,
            }
        )
    assert len(out) == len({c["id"] for c in out})
    return out


def child(args):
    if args.package:
        sys.path.insert(0, str(Path(args.package).resolve()))
    package = "sympy_bela.sympy" if args.engine == "sympy_bela" else args.engine
    s = importlib.import_module(package)
    if args.engine == "sympy":
        assert s.__version__ == "1.14.0", s.__version__
        from sympy.external.gmpy import GROUND_TYPES

        assert GROUND_TYPES == args.ground_types, GROUND_TYPES
    else:
        from sympy_bela._engine import set_num_threads

        set_num_threads(1)
    import random

    random.seed(0)
    sys.set_int_max_str_digits(0)
    case = next(c for c in cases() if c["id"] == args.child)
    ns = {}
    exec(f"from {package} import *", ns)  # noqa: S102 - repository corpus
    exec(case["setup"], ns)  # noqa: S102 - repository corpus
    prep = case["prep"].replace("from {engine}", f"from {package}")
    exec(prep.replace("{engine}", args.engine), ns)  # noqa: S102
    code = compile(case["code"], case["id"], "exec")
    importlib.import_module(package + ".core.cache").clear_cache()
    if args.profile_case:
        profiler = cProfile.Profile()
        profiler.runcall(exec, code, ns)
        stats = pstats.Stats(profiler).strip_dirs().stats
        entries = sorted(stats.items(), key=lambda row: row[1][2], reverse=True)
        print(
            "PROFILE "
            + json.dumps(
                [
                    {
                        "call": f"{file}:{line}({function})",
                        "self_ms": row[2] * 1e3,
                        "total_ms": row[3] * 1e3,
                    }
                    for (file, line, function), row in entries
                    if "_lsprof.Profiler" not in function
                    and function != "<built-in method builtins.exec>"
                ][:8]
            ),
            flush=True,
        )
        return
    count = None
    if args.instructions:
        from just.benchmarks.bench_native_calls import instruction_counter

        count = instruction_counter()
    print("START " + json.dumps({"monotonic": time.monotonic()}), flush=True)
    start_instructions = count() if count is not None else None
    cpu = time.process_time()
    wall = time.perf_counter()
    exec(code, ns)  # noqa: S102 - repository corpus
    wall = time.perf_counter() - wall
    cpu = time.process_time() - cpu
    instructions = count() - start_instructions if count is not None else None
    result = ns["result"]
    row = {
        "status": "ok",
        "wall": wall,
        "cpu": cpu,
        "engine": args.engine,
        "version": s.__version__,
        "package": s.__file__,
        "type": type(result).__module__ + "." + type(result).__qualname__,
    }
    if instructions is not None:
        row["instructions"] = instructions
    print("TIMING " + json.dumps(row), flush=True)
    # Serialization is outside the operation timer, but retained in full.
    row["str"] = str(result)
    row["srepr"] = s.srepr(result)
    row["sha256"] = hashlib.sha256(row["srepr"].encode()).hexdigest()
    if args.engine == "sympy":
        row["ground_types"] = args.ground_types
        if args.ground_types == "flint":
            import flint

            row["python_flint_version"] = flint.__version__
    else:
        import sympy_bela._sympy_bela as native

        row["native"] = native.__file__
    print("RESULT " + json.dumps(row), flush=True)


def run(args):
    root = Path(args.output).resolve()
    root.mkdir(parents=True, exist_ok=True)
    manifest = cases()
    (root / "manifest.json").write_text(
        json.dumps(manifest, indent=2), encoding="utf-8", newline="\n"
    )
    todo = [
        c for c in manifest if not args.match or any(k in c["id"] for k in args.match)
    ]
    selected = timing_engines(args.engines.split(","), args.ground_types)
    rows = []
    for index, case in enumerate(todo):
        for repeat in range(args.repeats):
            engines = list(selected)
            if (index + repeat) % 2:
                engines.reverse()
            for engine in engines:
                key = f"{manifest.index(case):03d}-{repeat}-{engine}"
                path = root / (key + ".json")
                if path.exists() and not args.force:
                    cached = json.loads(path.read_text(encoding="utf-8"))
                    if not args.instructions or "instructions" in cached:
                        rows.append(cached)
                        continue
                cmd = [
                    args.python or sys.executable,
                    str(Path(__file__).resolve()),
                    "--child",
                    case["id"],
                    "--engine",
                    timing_module(engine) if timing_ground(engine) else "sympy_bela",
                    "--ground-types",
                    timing_ground(engine) or "python",
                ]
                if args.instructions:
                    cmd.append("--instructions")
                package = {
                    "before": args.baseline,
                    "bela-flint": args.flint_package,
                }.get(engine, args.package)
                if not timing_ground(engine) and package:
                    cmd += ["--package", package]
                env = dict(
                    os.environ,
                    PYTHONHASHSEED="0",
                    OMP_NUM_THREADS="1",
                    OPENBLAS_NUM_THREADS="1",
                    MKL_NUM_THREADS="1",
                    RAYON_NUM_THREADS="1",
                )
                env = timing_env(engine, env)
                timeout = args.timeout
                # A completed native call plus a censored SymPy run can
                # establish a non-qualifying control without spending three
                # full long timeouts. Keep inputs and all three attempts; only
                # shorten later SymPy censoring bounds, and report bounds, not
                # invented medians. A potentially slower native case always
                # retains the full budget.
                native_done = [
                    r["wall"]
                    for r in rows
                    if r["case"] == case["id"]
                    and r["engine"] == "sympy_bela"
                    and r["status"] == "ok"
                ]
                if timing_ground(engine) and native_done and not args.fixed_timeout:
                    timeout = min(timeout, max(10.0, 3 * max(native_done) + 5))
                start = time.monotonic()
                try:
                    proc = subprocess.run(
                        cmd,
                        cwd=ROOT,
                        env=env,
                        capture_output=True,
                        text=True,
                        timeout=timeout,
                        check=False,
                        encoding="utf-8",
                    )
                    (root / (key + ".stderr")).write_text(
                        proc.stderr, encoding="utf-8", newline="\n"
                    )
                    results = [
                        ln[7:]
                        for ln in proc.stdout.splitlines()
                        if ln.startswith("RESULT ")
                    ]
                    if proc.returncode == 0 and results:
                        row = json.loads(results[-1])
                    else:
                        row = {
                            "status": "error",
                            "returncode": proc.returncode,
                            "error": proc.stderr[-4000:],
                        }
                except subprocess.TimeoutExpired as exc:
                    row = {"status": "timeout", "timeout": timeout}
                    text = exc.stdout or b""
                    if isinstance(text, bytes):
                        text = text.decode(errors="replace")
                    starts = [
                        ln[6:] for ln in text.splitlines() if ln.startswith("START ")
                    ]
                    if starts:
                        row["operation_lower_bound"] = (
                            time.monotonic() - json.loads(starts[-1])["monotonic"]
                        )
                    timings = [
                        ln[7:] for ln in text.splitlines() if ln.startswith("TIMING ")
                    ]
                    if timings:
                        row.update(
                            timing=json.loads(timings[-1]),
                            status="serialization-timeout",
                        )
                row.update(
                    case=case["id"],
                    repeat=repeat,
                    engine=engine,
                    process_wall=time.monotonic() - start,
                )
                path.write_text(
                    json.dumps(row, indent=2), encoding="utf-8", newline="\n"
                )
                rows.append(row)
                print(
                    f"{index + 1}/{len(todo)} {case['id']} {repeat + 1} {engine}: "
                    f"{row.get('wall', row['status'])}",
                    flush=True,
                )
    summary = []
    for case in todo:
        record = {"case": case["id"], "origin": case["origin"], "size": case["size"]}
        for engine in selected:
            samples = [
                r for r in rows if r["case"] == case["id"] and r["engine"] == engine
            ]
            record[engine] = {
                "status": [r["status"] for r in samples],
                "median_lower_bound": statistics.median(
                    r.get("wall", r.get("operation_lower_bound", 0.0)) for r in samples
                ),
            }
            if len(samples) == args.repeats and all(
                r["status"] == "ok" for r in samples
            ):
                record[engine].update(
                    wall=[r["wall"] for r in samples],
                    median=statistics.median(r["wall"] for r in samples),
                    cpu=[r["cpu"] for r in samples],
                    median_cpu=statistics.median(r["cpu"] for r in samples),
                )
                if all("instructions" in r for r in samples):
                    counts = [r["instructions"] for r in samples]
                    record[engine].update(
                        instructions=counts,
                        median_instructions=statistics.median(counts),
                    )
        winner = fastest_sympy(record, "median")
        if winner and "median" in record.get("sympy_bela", {}):
            engine, result = winner
            record["fastest_sympy"] = engine
            record["sympy"] = result
            a, b = record["sympy_bela"]["median"], result["median"]
            record.update(
                loss=a - b,
                speedup=b / a,
                qualifies=b / a <= 1.5,
                cross_engine_srepr_equal=all(
                    r["srepr"]
                    == next(
                        t["srepr"]
                        for t in rows
                        if t["case"] == case["id"]
                        and t["engine"] == engine
                        and t["repeat"] == r["repeat"]
                    )
                    for r in rows
                    if r["case"] == case["id"] and r["engine"] == "sympy_bela"
                ),
            )
        elif "median" in record.get("sympy_bela", {}):
            peers = [record[e] for e in selected if timing_ground(e)]
            if peers and all(
                peer["median_lower_bound"] > 1.5 * max(record["sympy_bela"]["wall"])
                for peer in peers
            ):
                record.update(qualifies=False, censored_faster_control=True)
        if all("median" in record.get(e, {}) for e in ["before", "after"]):
            expected = {
                r["repeat"]: r
                for r in rows
                if r["case"] == case["id"] and r["engine"] == "before"
            }
            actual = [
                r for r in rows if r["case"] == case["id"] and r["engine"] == "after"
            ]
            for r in actual:
                for field in ["type", "str", "srepr"]:
                    assert r[field] == expected[r["repeat"]][field], (case["id"], field)
            record.update(
                native_byte_identical=True,
                native_speedup=record["before"]["median"] / record["after"]["median"],
            )
        summary.append(record)
    summary.sort(key=lambda r: r.get("loss", -float("inf")), reverse=True)
    (root / "summary.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8", newline="\n"
    )
    for r in summary:
        if r.get("qualifies"):
            print(f"LOSS {r['loss']:.6f}s speedup {r['speedup']:.3f}x {r['case']}")


def profiles(args):
    root = Path(args.output)
    rows = json.loads((root / "summary.json").read_text(encoding="utf-8"))
    profiles_path = root / "profiles"
    profiles_path.mkdir(exist_ok=True)
    for i, row in enumerate(rows):
        if row.get("speedup", 1.0) >= 1 / 1.10:
            continue
        if args.match and not any(k in row["case"] for k in args.match):
            continue
        path = profiles_path / f"{i:03}.json"
        if path.exists() and not args.force:
            continue
        output = {"case": row["case"], "engines": {}}
        peer = row.get("fastest_sympy", "sympy-flint")
        for engine in (peer, "sympy_bela"):
            cmd = [
                args.python,
                __file__,
                "--child",
                row["case"],
                "--engine",
                timing_module(engine),
                "--ground-types",
                timing_ground(engine) or "python",
                "--profile-case",
            ]
            if engine == "sympy_bela" and args.package:
                cmd += ["--package", args.package]
            env = dict(
                os.environ,
                PYTHONHASHSEED="0",
                OMP_NUM_THREADS="1",
                OPENBLAS_NUM_THREADS="1",
                MKL_NUM_THREADS="1",
                RAYON_NUM_THREADS="1",
            )
            try:
                proc = subprocess.run(
                    cmd,
                    cwd=ROOT,
                    env=timing_env(engine, env),
                    capture_output=True,
                    text=True,
                    encoding="utf-8",
                    timeout=args.timeout,
                    check=False,
                )
            except subprocess.TimeoutExpired:
                result = {"status": "timeout"}
            else:
                profile = next(
                    (
                        line[8:]
                        for line in proc.stdout.splitlines()
                        if line.startswith("PROFILE ")
                    ),
                    None,
                )
                result = (
                    {"status": "ok", "profile": json.loads(profile)}
                    if proc.returncode == 0 and profile
                    else {"status": "error", "error": proc.stderr[-4000:]}
                )
            output["engines"][engine] = result
        path.write_text(json.dumps(output, indent=2) + "\n", encoding="utf-8")
        print(f"Profiled {row['case']}: {path}", flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--child")
    ap.add_argument("--engine", choices=["sympy_bela", "sympy"])
    ap.add_argument("--engines", default="sympy,sympy_bela")
    ap.add_argument("--ground-types", choices=(*GROUND_TYPES, "both"), default="both")
    ap.add_argument("--package", help="frozen pure-Rust package root")
    ap.add_argument(
        "--flint-package", help="frozen FLINT-enabled root for --engines bela-flint"
    )
    ap.add_argument(
        "--baseline", help="frozen native package for --engines before,after"
    )
    ap.add_argument(
        "--python",
        default=str(
            ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        ),
    )
    ap.add_argument("--output", default="target/slower-than-sympy/survey")
    ap.add_argument("--repeats", type=int, default=3)
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument(
        "--fixed-timeout",
        action="store_true",
        help="use the same timeout on every trial",
    )
    ap.add_argument("--match", action="append")
    ap.add_argument("--force", action="store_true")
    ap.add_argument(
        "--instructions", action="store_true", help="count retired instructions (macOS)"
    )
    ap.add_argument(
        "--profile", action="store_true", help="profile existing cases over 1.10x"
    )
    ap.add_argument("--profile-case", action="store_true", help=argparse.SUPPRESS)
    args = ap.parse_args()
    if args.instructions and sys.platform != "darwin":
        ap.error("--instructions requires the macOS process counter")
    engines = set(args.engines.split(","))
    if engines - {
        "before",
        "after",
        "sympy_bela",
        "bela-flint",
        "sympy",
        "sympy-python",
        "sympy-flint",
    }:
        ap.error(f"unknown engine in {args.engines!r}")
    if "before" in engines and not args.baseline:
        ap.error("before/after measurements require --baseline")
    if "bela-flint" in engines and not args.flint_package:
        ap.error("bela-flint requires --flint-package")
    if args.flint_package:
        for package in (args.flint_package, args.package):
            if not package or not (Path(package) / "sympy_bela" / "__init__.py").is_file():
                ap.error(
                    "provide valid, frozen package roots via --package and --flint-package"
                )
        if Path(args.flint_package).resolve() == Path(args.package).resolve():
            ap.error("the pure-Rust and FLINT package roots must be different")
    if args.repeats < 1:
        ap.error("--repeats must be positive")
    if args.child:
        try:
            child(args)
        except Exception:
            traceback.print_exc()
            raise
    elif args.profile:
        profiles(args)
    else:
        run(args)


if __name__ == "__main__":
    main()
