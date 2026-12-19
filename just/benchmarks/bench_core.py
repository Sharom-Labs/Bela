# /// script
# requires-python = ">=3.12"
# ///
"""Matched, batched public core API timings; imports/setup outside timers.

Each engine runs in its own fresh process. Retained-input and discarded-result
cases are distinguished so wrapper lifetimes cannot silently change the work.
Reported ns/call include Python loop overhead (not subtracted).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import cProfile
import json
import os
import pstats
import statistics
import timeit
from time import perf_counter, process_time

import slots

from just.benchmarks.sympy_ground import (
    check_ground_types,
    fastest_sympy,
    timing_engines,
    timing_env,
    timing_module,
)

ROOT = Path(__file__).resolve().parents[2]

CASES = {
    "gf_degree(3 coefficients)": "gf_degree([1, 2, 3])",
    "gf_degree(1024 coefficients)": "gf_degree(dense_nonzero)",
    "gf_LC(3 coefficients)": "gf_LC([1, 2, 3], ZZ)",
    "gf_LC(1024 coefficients)": "gf_LC(dense_nonzero, ZZ)",
    "gf_TC(3 coefficients)": "gf_TC([1, 2, 3], ZZ)",
    "gf_TC(1024 coefficients)": "gf_TC(dense_nonzero, ZZ)",
    "Eq(symbol, integer)": "Eq(x, 2)",
    "Eq(real symbol, rational)": "Eq(real_symbol, half)",
    "Eq(integer, integer)": "Eq(integer, 2)",
    "Eq(rational, rational)": "Eq(half, third)",
    "Ge(rational, rational)": "Ge(half, third)",
    "Eq(large integer, self)": "Eq(large_integer, large_integer)",
    "nT(aabbcde)": "nT('aabbcde')",
    "nT(aabbcde, 4)": "nT('aabbcde', 4)",
    "_nT(100,98)": "_nT(100, 98)",
    "_nT(60,20)": "_nT(60, 20)",
    "_nT(500,250)": "_nT(500, 250)",
    "monomial_lcm(3 powers)": "monomial_lcm((1, 4, 2), (3, 2, 0))",
    "monomial_lcm(1024 powers)": "monomial_lcm(long_powers, long_powers)",
    "sdm_monomial_lcm(3 powers)": "sdm_monomial_lcm((5, 1, 4, 2), (5, 3, 2, 0))",
    "sdm_LC(1 term)": "sdm_LC(small_module, ZZ)",
    "sdm_LC(512 terms)": "sdm_LC(large_module, ZZ)",
    "dup_l1_norm(4 coefficients)": "dup_l1_norm([1, -4, 2, -3], ZZ)",
    "dup_l1_norm(1024 coefficients)": "dup_l1_norm(dense_nonzero, ZZ)",
    "gf_from_int_poly(5 coefficients)": "gf_from_int_poly([1, 0, 7, 2, 20], 5)",
    "gf_to_int_poly(5 coefficients)": "gf_to_int_poly([1, 0, 4, 2, 3], 5)",
    "gf_to_int_poly(nonsymmetric)": "gf_to_int_poly(dense_nonzero, 5, False)",
    "gf_from_int_poly(1024 coefficients)": "gf_from_int_poly(long_powers, 5)",
    "Expr subclass registration": "register_subclass()",
    "QQ(t)(7)": "fraction_domain(7)",
    "QQ(t) polynomial product": "fraction_a * fraction_b",
    "ddm_ineg(2x2 integers)": "ddm_ineg(add_a)",
    "ddm_imul(2x2, -1)": "ddm_imul(add_a, -1)",
    "ddm_irmul(2x2, -1)": "ddm_irmul(add_a, -1)",
    "ddm_ineg(16x16 integers)": "ddm_ineg(add_large_a)",
    "ddm_iadd(2x2 integers)": "ddm_iadd(add_a, add_b)",
    "ddm_isub(2x2 integers)": "ddm_isub(add_a, add_b)",
    "ddm_iadd(16x16 integers)": "ddm_iadd(add_large_a, add_large_b)",
    "ddm_imatmul(2x2 integers)": "ddm_imatmul(add_a, add_b, add_b)",
    "ddm_imatmul(16x16 integers)": "ddm_imatmul(add_large_a, add_large_b, add_large_b)",
    "Union(33 points, half-line)": "Union(union_points, union_half_line)",
    "monomial_mul(3 powers)": "monomial_mul((2, 1, 7), (3, 4, 5))",
    "sdm_monomial_mul(3 powers)": "sdm_monomial_mul((5, 2, 1, 7), (3, 4, 5))",
    "monomial_mul(1024 powers)": "monomial_mul(long_powers, long_powers)",
    "sdm_monomial_deg(3 powers)": "sdm_monomial_deg((5, 2, 1, 7))",
    "monomial_deg(3 powers)": "monomial_deg((2, 1, 7))",
    "sdm_monomial_deg(1024 powers)": "sdm_monomial_deg(long_sdm_monomial)",
    "Integer(7), discarded": "Integer(7)",
    "Integer(7), retained": "Integer(7)",
    "Integer(large), discarded": "Integer(123456789012345678901234567890)",
    "Rational(2, 3), discarded": "Rational(2, 3)",
    "ImaginaryUnit()": "ImaginaryUnit()",
    "S.ImaginaryUnit": "S.ImaginaryUnit",
    "Basic()": "Basic()",
    "Basic(x, y)": "Basic(x, y)",
    "Expr()": "Expr()",
    "Expr(x, y)": "Expr(x, y)",
    "integer.args": "integer.args",
    "symbol.args": "x.args",
    "sum.args": "expr.args",
    "hash(integer)": "hash(integer)",
    "hash(symbol)": "hash(x)",
    "hash(sum)": "hash(expr)",
    "symbol equality": "x == y",
    "sum equality": "expr == expr2",
    "Symbol('x')": "Symbol('x')",
    "x + y": "x + y",
    "x * y": "x * y",
    "x ** 2": "x ** 2",
    "core.logic.And(3 labels)": "LogicAnd(*labels[:3])",
    "core.logic.And(512 labels)": "LogicAnd(*labels)",
    "dup_copy(1024 coefficients)": "dup_copy(dense_nonzero)",
    "dmp_copy(8x8 coefficients)": "dmp_copy(dense_nested, 1)",
    "dup_strip(1024 nonzero)": "dup_strip(dense_nonzero)",
    "dup_strip(1024 leading zeros)": "dup_strip(dense_leading)",
    "dup_degree(1024 coefficients)": "dup_degree(dense_nonzero)",
    "dmp_degree(8x8 coefficients)": "dmp_degree(dense_nested, 1)",
}


def child(args):
    import importlib

    package = "sympy_bela.sympy" if args.child == "sympy_bela" else args.child
    s = importlib.import_module(package)
    if args.child == "sympy":
        check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
    # Its top-level numerical domains are deferred by bela, so copying its
    # module dictionary before resolving ZZ can leave a timed name unbound.
    names = {name: getattr(s, name) for name in s.__all__}
    counts = importlib.import_module(package + ".functions.combinatorial.numbers")
    names.update(_nT=counts._nT, nT=counts.nT)
    names["ImaginaryUnit"] = importlib.import_module(
        package + ".core.numbers"
    ).ImaginaryUnit
    names["LogicAnd"] = importlib.import_module(package + ".core.logic").And
    names["labels"] = [f"label_{i}" for i in range(512)]
    fraction_domain = s.QQ.frac_field("t")
    t = fraction_domain.gens[0]
    names.update(fraction_domain=fraction_domain, fraction_a=t + 1, fraction_b=t - 1)
    dense_matrix = importlib.import_module(package + ".polys.matrices.dense")
    names.update(
        ddm_ineg=dense_matrix.ddm_ineg,
        ddm_imul=dense_matrix.ddm_imul,
        ddm_irmul=dense_matrix.ddm_irmul,
        ddm_iadd=dense_matrix.ddm_iadd,
        ddm_isub=dense_matrix.ddm_isub,
        ddm_imatmul=dense_matrix.ddm_imatmul,
        add_a=[[1, 2], [3, 4]],
        add_b=[[1, 2], [3, 4]],
        add_large_a=[[1] * 16 for _ in range(16)],
        add_large_b=[[1] * 16 for _ in range(16)],
    )
    monomials = importlib.import_module(package + ".polys.monomials")
    names.update(monomial_mul=monomials.monomial_mul, long_powers=(1,) * 1024)
    names["sdm_monomial_mul"] = importlib.import_module(
        package + ".polys.distributedmodules"
    ).sdm_monomial_mul
    names["monomial_deg"] = monomials.monomial_deg
    names["monomial_lcm"] = monomials.monomial_lcm
    names["sdm_monomial_lcm"] = importlib.import_module(
        package + ".polys.distributedmodules"
    ).sdm_monomial_lcm
    galois = importlib.import_module(package + ".polys.galoistools")
    names.update(
        gf_degree=galois.gf_degree,
        gf_LC=galois.gf_LC,
        gf_TC=galois.gf_TC,
        gf_from_int_poly=galois.gf_from_int_poly,
        gf_to_int_poly=galois.gf_to_int_poly,
    )
    names["sdm_LC"] = importlib.import_module(
        package + ".polys.distributedmodules"
    ).sdm_LC
    names.update(
        small_module=[((0, 1, 2), 3)],
        large_module=[((i, 1, 2), i + 1) for i in range(512, 0, -1)],
    )
    names["sdm_monomial_deg"] = importlib.import_module(
        package + ".polys.distributedmodules"
    ).sdm_monomial_deg
    names.update(
        long_sdm_monomial=(5,) + (1,) * 1024,
        union_points=s.FiniteSet(*range(-32, 1)),
        union_half_line=s.Interval(0, s.oo),
    )
    names["dup_l1_norm"] = importlib.import_module(
        package + ".polys.densearith"
    ).dup_l1_norm
    dense = importlib.import_module(package + ".polys.densebasic")
    names.update(
        dup_copy=dense.dup_copy,
        dmp_copy=dense.dmp_copy,
        dup_strip=dense.dup_strip,
        dup_degree=dense.dup_degree,
        dmp_degree=dense.dmp_degree,
        dense_nonzero=[1] * 1024,
        dense_nested=[[1] * 8 for _ in range(8)],
        dense_leading=[0] * 1024 + [1, 2, 3],
    )
    x, y = s.symbols("x y")
    names.update(
        x=x,
        y=y,
        expr=x + y,
        expr2=x + 2 * y,
        integer=s.Integer(42),
        real_symbol=s.Symbol("real_symbol", real=True),
        half=s.Rational(1, 2),
        third=s.Rational(1, 3),
        large_integer=s.Integer(1 << 4096),
    )

    def register_subclass():
        return type("Probe", (s.Expr,), {})(x)

    names["register_subclass"] = register_subclass
    results = {}
    for name, source in CASES.items():
        if args.only and not any(term in name for term in args.only):
            continue
        if name == "Integer(7), retained":
            names["retained"] = s.Integer(7)
        # Keep the larger algorithm probe bounded while measuring identical
        # batches on both engines; store the actual per-case iteration count.
        bounded = (
            name.startswith(("nT(", "Union("))
            or name == "_nT(500,250)"
            or "512 labels" in name
            or "1024 powers" in name
            or "16x16" in name
            or "registration" in name
        )
        number = min(args.number, 100) if bounded else args.number
        timer = timeit.Timer(source, globals=names, timer=process_time)
        timer.timeit(number=100)  # explicitly warm, including constructor caches
        cpu = [timer.timeit(number=number) / number for _ in range(args.repeat)]
        wall_timer = timeit.Timer(source, globals=names, timer=perf_counter)
        wall = wall_timer.timeit(number=number) / number
        results[name] = {"cpu": cpu, "wall": wall, "number": number}
        if args.profile:
            profiler = cProfile.Profile()
            profiler.runcall(timer.timeit, number=min(number, 1000))
            stats = pstats.Stats(profiler).strip_dirs().stats
            entries = sorted(stats.items(), key=lambda row: row[1][2], reverse=True)
            results[name]["profile"] = [
                {"call": f"{file}:{line}({function})", "self_ms": row[2] * 1e3}
                for (file, line, function), row in entries
                if function not in {"disable", "timeit", "inner"}
                and file != "<timeit-src>"
            ][:5]
        names.pop("retained", None)
    print(json.dumps(results))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--number", type=int, default=20000)
    p.add_argument("--repeat", type=int, default=5)
    p.add_argument(
        "--output", type=Path, default=ROOT / "target/profiles/core-api.json"
    )
    p.add_argument(
        "--only", action="append", help="only cases matching a substring (repeatable)"
    )
    p.add_argument(
        "--profile",
        action="store_true",
        help="include a separate Python call profile per case",
    )
    p.add_argument("--child", choices=("sympy", "sympy_bela"))
    args = p.parse_args()
    if args.number < 1 or args.repeat < 1:
        p.error("--number and --repeat must be positive")
    if args.child:
        child(args)
        return
    python = (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    results = {}
    for engine in timing_engines(("sympy", "sympy_bela")):
        proc = slots.run(
            [
                str(python),
                __file__,
                "--child",
                timing_module(engine),
                "--number",
                str(args.number),
                "--repeat",
                str(args.repeat),
                *[word for term in args.only or [] for word in ("--only", term)],
                *(["--profile"] if args.profile else []),
            ],
            cwd=ROOT,
            env=timing_env(engine, dict(os.environ, PYTHONHASHSEED="0")),
            capture_output=True,
            text=True,
            check=True,
        )
        results[engine] = json.loads(proc.stdout)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(
            {"number": args.number, "repeat": args.repeat, "results": results}, indent=2
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    rows = []
    for name in results["sympy_bela"]:
        medians = {
            e: {"cpu": statistics.median(r[name]["cpu"])} for e, r in results.items()
        }
        peer, data = fastest_sympy(medians, "cpu")
        rs = medians["sympy_bela"]["cpu"]
        rows.append((rs / data["cpu"], name, medians, peer))
    print(
        " bela/best   Python ns   FLINT ns    bela ns  operation (warm median process CPU)"
    )
    for ratio, name, medians, peer in sorted(
        rows, key=lambda row: row[0], reverse=True
    ):
        times = " ".join(
            f"{medians[e]['cpu'] * 1e9:11.1f}"
            for e in timing_engines(("sympy", "sympy_bela"))
        )
        print(f"{ratio:11.2f}x {times}  {name} ({peer})")
    print(f"Samples: {args.output}")


if __name__ == "__main__":
    main()
