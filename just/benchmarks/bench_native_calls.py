# /// script
# requires-python = ">=3.12"
# ///
"""Per-call cost of small shared-native-API calls: bela vs SymPy.

Each engine runs in its own fresh process (min of --repeat runs of up to
--number calls, warm). The two expensive proof calls are capped below so
checking tiny adapter calls does not spend hours redoing proofs. The cost
of the shared adapter (binding, value
conversion, host setup) dominates these one-line calls, so this tracks it.
The measure is instructions retired per call where the platform counts them
for a process (macOS: `proc_pid_rusage`; stable under load), else ns.

`--check` guards it without SymPy: every case's bela cost, in units of an
empty Python function call measured in the same process (machine speed
cancels), must stay within `bench/native_call_budget.json`; `--update`
rewrites the budget from this run (the measured units plus 30% headroom,
never loosening an existing entry unless `--loosen`).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import subprocess
import timeit

from just.benchmarks.sympy_ground import (
    SYMPY_ENGINES,
    check_ground_types,
    timing_env,
    timing_module,
)

ROOT = Path(__file__).resolve().parents[2]
BUDGET = ROOT / "bench" / "native_call_budget.json"

SETUP = """
from {m} import *
x, y, z = symbols('x y z')
AG = QQ.old_poly_ring(x, y)
AGI = AG.ideal(x**2, y**2)
AGZ = AG.ideal()
AGQ = AG.quotient_ring(AGI)
from {m}.printing.str import StrPrinter
AGPR = StrPrinter()
AGD = QQ.old_poly_ring(x, order="ilex").convert(x/(1+x))
e = (x + 1)/(y - 2)
f = x**2 + 2*x*y + sin(x)
p = x**2 - 1
M = Matrix([[1, 2], [3, 4]])
d = {{x: 2}}
d2 = {{x: 2, y: 3}}
def _empty():
    pass
IM = ImmutableMatrix([[1, 2], [3, 4]])
g = lambda t: t + 1
from {m}.polys.rings import ring
from {m}.polys.matrices import DM
q = QQ(1, 2)
D = DM([[1, 2], [3, 4]], ZZ)
from {m}.polys.densearith import dup_add
from {m}.polys.densetools import dup_eval
from {m}.polys.densearith import dup_mul, dup_sub, dup_mul_ground
from {m}.polys.densetools import dup_diff
from {m}.polys.densebasic import dup_LC, dmp_degree, dmp_strip
from {m}.polys.densebasic import dmp_zero_p, dmp_zero, dmp_ground, dmp_ground_p
from {m}.polys.densebasic import dmp_ground_LC, dmp_ground_TC
from {m}.polys.galoistools import gf_add
from {m}.physics.vector import dynamicsymbols
from {m}.core.expr import unchanged
f8 = [1, 2, 3, 4, 5, 6, 7, 8]
g8 = [3, 4, 5, 6, 7, 8, 9, 10]
I02 = Interval(0, 2)
I13 = Interval(1, 3)
Lx2 = Lambda(x, x**2)
from {m}.logic.inference import pl_true, entails
from {m}.logic.boolalg import gateinputcount, anf_coeffs
from {m}.polys.numberfields.modules import to_col
from {m}.polys.numberfields.utilities import extract_fundamental_discriminant
B = x & y
B2 = y & x
mdl = {{x: True, y: True}}
R1 = x > 1
wa = Wild('a')
sa = sin(wa)
ta = tan(wa)
E1 = log(sin(x)) + tan(sin(x**2))
isnum = lambda t: t.is_Number
sq = lambda t: t**2
IS = Integral(f, (x, 0, y))
A3 = x + y + 3
NF = x**2 + x/3
from {m}.polys.polyutils import dict_from_expr
from {m}.polys.galoistools import gf_to_dict
q3 = x**3 - x - 1
r3 = x**3 + x + 1
R5, t5 = ring("t", FF(5))
from {m}.simplify.fu import fu
from {m}.simplify.cse_main import cse
CE = (x + y)**2 + sin(x + y)
FM = Matrix([[sin(x), x], [y, sin(y)]])
TR = sin(x)**2 + cos(x)**2
xs = {{x}}
a5, b5, c5 = t5 + 1, 3*t5 + 2, t5**3 + 1
from {m}.logic.algorithms.dpll2 import dpll_satisfiable as dpll2_sat
SAT3 = (x | y) & (~x | z) & (~z | y)
from {m}.logic.boolalg import bool_minterm, truth_table, term_to_integer
from {m}.logic.utilities.dimacs import load as dimacs_load
xyz = [x, y, z]
from {m}.logic.boolalg import conjuncts, to_int_repr, ANFform
from {m}.logic.inference import PropKB
from {m}.logic.algorithms.dpll import find_pure_symbol_int_repr, unit_propagate_int_repr
from {m}.logic.algorithms.dpll import dpll as dpll_expr
from {m}.matrices.expressions.applyfunc import ElementwiseApplyFunction
KB1 = PropKB(x | y)
B3 = x & y & z
CL = [x | y, ~x | z]
CLI = [{{1, -2}}, {{-2, -3}}, {{3, 1}}]
XM = MatrixSymbol('X', 2, 2)
zz_add = ZZ.add
from {m}.combinatorics.free_groups import FreeGroup, free_group, xfree_group
from {m}.polys.specialpolys import (f_polys, w_polys, fateman_poly_F_1,
    fateman_poly_F_2, fateman_poly_F_3, dmp_fateman_poly_F_1,
    dmp_fateman_poly_F_2, dmp_fateman_poly_F_3)
BR, bx, by = ring('x,y', ZZ)
BL, bl = ring('y', ZZ)
bf = bx**3*by + 5*bx + by**2
bg = bl + 1
from {m}.simplify.simplify import dotprodsimp
LLM = Matrix([[1, 2, 3], [3, 4, 5]])
SS = SparseMatrix([[3, 1], [1, 2]])
SRHS = Matrix([1, 1])
SA = Matrix([[1, 2], [3, 4]])
from {m}.polys.heuristicgcd import heugcd
from {m}.polys.modulargcd import (modgcd_univariate, modgcd_bivariate,
    modgcd_multivariate, func_field_modgcd)
GR, gx, gy, gz = ring('gx,gy,gz', ZZ)
gh = gx - gy*gz + 3
gf = gh*(gx**2*gz - gy)
gg = gh*(gx + gy + gz**2)
GU, gu = ring('gu', ZZ)
guf = (gu**7 + 5*gu + 3)*(gu - 11)**2
gug = (gu**7 + 5*gu + 3)*(3*gu + 1)
GB, gbx, gby = ring('gbx,gby', ZZ)
gbh = gbx**3*gby + 7*gby**2 - 2
gbf = gbh*(gbx - gby)**3
gbg = gbh*(5*gbx + 2*gby)
GA, ga = ring('ga', QQ.algebraic_field(sqrt(2)))
gaf, gag = ga**4 - 4, ga**2 + 2*sqrt(2)*ga + 2
"""

# name -> statement (all migrated to the shared table)
CASES = {
    "ring-gcd: heugcd(f, g)": "heugcd(gf, gg)",
    "ring-gcd: modgcd_univariate(f, g)": "modgcd_univariate(guf, gug)",
    "ring-gcd: modgcd_bivariate(f, g)": "modgcd_bivariate(gbf, gbg)",
    "ring-gcd: modgcd_multivariate(f, g)": "modgcd_multivariate(gf, gg)",
    "ring-gcd: func_field_modgcd(f, g)": "func_field_modgcd(gaf, gag)",
    "bridge: M.lll()": "LLM.lll()",
    "bridge: M.lll_transform()": "LLM.lll_transform()",
    "bridge: S.solve(rhs)": "SS.solve(SRHS)",
    "bridge: S.solve_least_squares(rhs)": "SS.solve_least_squares(SRHS)",
    "bridge: S.scalar_multiply(x)": "SS.scalar_multiply(x)",
    "bridge: M.add(M)": "SA.add(SA)",
    "bridge: dotprodsimp(TR)": "dotprodsimp(TR)",
    "special: f_polys()": "f_polys()",
    "special: w_polys()": "w_polys()",
    "special: fateman_poly_F_1(1)": "fateman_poly_F_1(1)",
    "special: fateman_poly_F_2(1)": "fateman_poly_F_2(1)",
    "special: fateman_poly_F_3(1)": "fateman_poly_F_3(1)",
    "special: dmp_fateman_poly_F_1(1, ZZ)": "dmp_fateman_poly_F_1(1, ZZ)",
    "special: dmp_fateman_poly_F_2(1, ZZ)": "dmp_fateman_poly_F_2(1, ZZ)",
    "special: dmp_fateman_poly_F_3(1, ZZ)": "dmp_fateman_poly_F_3(1, ZZ)",
    "special: R.fateman_poly_F_1()": "BR.fateman_poly_F_1()",
    "special: R.fateman_poly_F_2()": "BR.fateman_poly_F_2()",
    "special: R.fateman_poly_F_3()": "BR.fateman_poly_F_3()",
    "special: R.dmp_trunc(f, g)": "BR.dmp_trunc(bf, bg)",
    "AG: _print_DMF(DMF)": "AGPR._print_DMF(AGD)",
    "AG: sstr(DMF)": "sstr(AGD)",
    "AI: repr(AGZ)": "repr(AGZ)",
    "AI: AGZ.is_zero()": "AGZ.is_zero()",
    "AI: AGZ.is_whole_ring()": "AGZ.is_whole_ring()",
    "AI: repr(AGI)": "repr(AGI)",
    "AI: AGI.is_zero()": "AGI.is_zero()",
    "AI: AGI.is_whole_ring()": "AGI.is_whole_ring()",
    "AG.free_module(2)": "AG.free_module(2)",
    "AG.ideal(x**2, y**2)": "AG.ideal(x**2, y**2)",
    "AG.quotient_ring(AGI)": "AG.quotient_ring(AGI)",
    "AGQ.free_module(2)": "AGQ.free_module(2)",
    "FreeGroup(x)": "FreeGroup(x)",
    "FreeGroup(None)": "FreeGroup(None)",
    "FreeGroup('x,y')": "FreeGroup('x,y')",
    "free_group('x,y')": "free_group('x,y')",
    "xfree_group('x,y')": "xfree_group('x,y')",
    "calibration: empty Python call": "_empty()",
    "calibration: capped Python call": "_empty()",
    "x.xreplace({x: 2})": "x.xreplace(d)",
    "e.xreplace({x: 2})": "e.xreplace(d)",
    "e.as_numer_denom()": "e.as_numer_denom()",
    "e.as_base_exp()": "e.as_base_exp()",
    "f.could_extract_minus_sign()": "f.could_extract_minus_sign()",
    "f.as_coeff_exponent(x)": "f.as_coeff_exponent(x)",
    "f.removeO()": "f.removeO()",
    "f.is_polynomial(x)": "f.is_polynomial(x)",
    "pi.evalf()": "pi.evalf()",
    "N(sqrt(2), 30)": "N(sqrt(2), 30)",
    "e.subs(x, 2)": "e.subs(x, 2)",
    "e.subs({x: 2, y: 3})": "e.subs(d2)",
    "e.count_ops()": "e.count_ops()",
    "sympify(7)": "sympify(7)",
    "sympify(x)": "sympify(x)",
    "S(2)": "S(2)",
    "expand(x + 1)": "expand(x + 1)",
    "(x + 1).expand()": "(x + 1).expand()",
    "factor(x**2 - 1)": "factor(p)",
    "f.diff(x)": "f.diff(x)",
    "M.det()": "M.det()",
    "sqrt(x)": "sqrt(x)",
    "sqrt(2)": "sqrt(2)",
    "cbrt(y)": "cbrt(y)",
    "Pow(x, 2)": "Pow(x, 2)",
    "x.atoms()": "x.atoms()",
    "f.has(x)": "f.has(x)",
    "count_ops(f)": "count_ops(f)",
    "symbols('a')": "symbols('a')",
    "symbols('a b', real=True)": "symbols('a b', real=True)",
    "ask(Q.positive(x), Q.positive(x))": "ask(Q.positive(x), Q.positive(x))",
    "refine(sqrt(x**2), Q.positive(x))": "refine(sqrt(x**2), Q.positive(x))",
    "solve(p, x)": "solve(p, x)",
    "sin(x).rewrite(exp)": "sin(x).rewrite(exp)",
    "x.dummy_eq(y)": "x.dummy_eq(y)",
    "latex(f)": "latex(f)",
    "sstr(f)": "sstr(f)",
    "ccode(f)": "ccode(f)",
    "pi.round(3)": "pi.round(3)",
    "IM.applyfunc(g)": "IM.applyfunc(g)",
    "M.tolist()": "M.tolist()",
    "M.xreplace({x: 2})": "M.xreplace(d)",
    "QQ.poly_ring(x, y)": "QQ.poly_ring(x, y)",
    "QQ.convert(1)": "QQ.convert(1)",
    "QQ.add(q, q)": "QQ.add(q, q)",
    "ring('x,y', ZZ)": "ring('x,y', ZZ)",
    "DM([[1, 2], [3, 4]], ZZ)": "DM([[1, 2], [3, 4]], ZZ)",
    "D.to_sparse()": "D.to_sparse()",
    "M.extract([0], [1])": "M.extract([0], [1])",
    "ZZ.convert(3)": "ZZ.convert(3)",
    "ZZ.add(2, 3)": "ZZ.add(2, 3)",
    "dup_add([], [], ZZ)": "dup_add([], [], ZZ)",
    "dup_add([1, 2], [3], ZZ)": "dup_add([1, 2], [3], ZZ)",
    "dup_add(f8, g8, ZZ)": "dup_add(f8, g8, ZZ)",
    "dup_eval([1, 2, 3], 2, ZZ)": "dup_eval([1, 2, 3], 2, ZZ)",
    "dynamicsymbols('q')": "dynamicsymbols('q')",
    "linsolve([x + y - 2, x - y], x, y)": "linsolve([x + y - 2, x - y], x, y)",
    "f.as_independent(x)": "f.as_independent(x)",
    "dup_LC([1, 2, 3], ZZ)": "dup_LC([1, 2, 3], ZZ)",
    "dmp_degree([[1], [2, 3]], 1)": "dmp_degree([[1], [2, 3]], 1)",
    "dmp_strip([[], [1, 2]], 1)": "dmp_strip([[], [1, 2]], 1)",
    "gf_add([3, 2, 4], [2, 2, 2], 5, ZZ)": "gf_add([3, 2, 4], [2, 2, 2], 5, ZZ)",
    "dup_sub(f8, g8, ZZ)": "dup_sub(f8, g8, ZZ)",
    "dup_mul([1, 2], [3, 4], ZZ)": "dup_mul([1, 2], [3, 4], ZZ)",
    "dup_mul(f8, g8, ZZ)": "dup_mul(f8, g8, ZZ)",
    "dup_mul_ground(f8, 3, ZZ)": "dup_mul_ground(f8, 3, ZZ)",
    "dup_diff(f8, 1, ZZ)": "dup_diff(f8, 1, ZZ)",
    "x.xreplace({})": "x.xreplace({})",
    "unchanged(cos, x)": "unchanged(cos, x)",
    "Interval(0, 2).intersect(Interval(1, 3))": "I02.intersect(I13)",
    "imageset(Lambda(x, x**2), Interval(0, 2))": "imageset(Lx2, I02)",
    # round 13A
    "sieve.search(25)": "sieve.search(25)",
    "25 in sieve": "25 in sieve",
    "sieve[10]": "sieve[10]",
    "list(sieve.primerange(7, 19))": "list(sieve.primerange(7, 19))",
    "list(sieve.totientrange(7, 18))": "list(sieve.totientrange(7, 18))",
    "intervals(x**2 - 1)": "intervals(p)",
    "to_col([1, 2, 3])": "to_col([1, 2, 3])",
    "NF: discriminant zero": "extract_fundamental_discriminant(0)",
    "NF: discriminant one": "extract_fundamental_discriminant(1)",
    "NF: discriminant zero keyword": "extract_fundamental_discriminant(a=0)",
    "NF: discriminant one keyword": "extract_fundamental_discriminant(a=1)",
    "NF: discriminant builtin float": "extract_fundamental_discriminant(0.0)",
    "NF: discriminant negative": "extract_fundamental_discriminant(-432)",
    "NF: discriminant positive": "extract_fundamental_discriminant(45)",
    "pl_true(x & y, {x: True, y: True})": "pl_true(B, mdl)",
    "entails(x, [x & y])": "entails(x, [B])",
    "gateinputcount(x & y)": "gateinputcount(B)",
    "anf_coeffs([1, 1, 1, 0])": "anf_coeffs([1, 1, 1, 0])",
    "(x & y).equals(y & x)": "B.equals(B2)",
    "(x > 1).as_set()": "R1.as_set()",
    "sin(x)": "sin(x)",
    "exp(x)": "exp(x)",
    "x**2": "x**2",
    "Pow(x, y)": "Pow(x, y)",
    "dup_LC([1, 2], ZZ)": "dup_LC([1, 2], ZZ)",
    # round 14B
    "E1.replace(sin, cos)": "E1.replace(sin, cos)",
    "E1.replace(sin(a), tan(a))": "E1.replace(sa, ta)",
    "E1.replace(is_Number, t**2)": "E1.replace(isnum, sq)",
    "f.has_free(x)": "f.has_free(x)",
    "Integral(f, (x, 0, y)).has_free(x)": "IS.has_free(x)",
    "(x + y + 3).as_coeff_add()": "A3.as_coeff_add()",
    "(x + y + 3).as_coeff_add(x)": "A3.as_coeff_add(x)",
    "posify(x + y + 3)": "posify(A3)",
    "nfloat(x**2 + x/3)": "nfloat(NF)",
    # round 14A
    "CRootOf(x**3 - x - 1, 0)": "CRootOf(q3, 0)",
    "RootSum(x**3 + x + 1, Lambda(x, x**2))": "RootSum(r3, Lx2)",
    "dict_from_expr(x**2 + 2*x*y + sin(x))": "dict_from_expr(f)",
    "R.gf_add(t + 1, 3*t + 2) over GF(5)": "R5.gf_add(a5, b5)",
    "R.gf_factor(t**3 + 1) over GF(5)": "R5.gf_factor(c5)",
    "R.to_gf_dense(t + 1) over GF(5)": "R5.to_gf_dense(a5)",
    "gf_to_dict([7, 3], 5)": "gf_to_dict([7, 3], 5)",
    # round 15B
    "x.as_coeff_add()": "x.as_coeff_add()",
    "(sin(x)**2 + cos(x)**2).equals(1)": "TR.equals(1)",
    "x.equals(y)": "x.equals(y)",
    "f.is_constant()": "f.is_constant()",
    "x.is_constant(y)": "x.is_constant(y)",
    "f.has_xfree({x})": "f.has_xfree(xs)",
    "M.replace(sin, cos)": "FM.replace(sin, cos)",
    "fu(sin(x)**2 + cos(x)**2)": "fu(TR)",
    "cse((x + y)**2 + sin(x + y))": "cse(CE)",
    # round 15A
    "satisfiable(x & y)": "satisfiable(B)",
    "satisfiable((x | y) & (~x | z) & (~z | y))": "satisfiable(SAT3)",
    "list(satisfiable(x | y, all_models=True))": "list(satisfiable(x | y, all_models=True))",
    "satisfiable(x & y, algorithm='dpll')": "satisfiable(B, algorithm='dpll')",
    "dpll2.dpll_satisfiable(x & y)": "dpll2_sat(B)",
    "bool_minterm(5, [x, y, z])": "bool_minterm(5, xyz)",
    "list(truth_table(x & y, [x, y]))": "list(truth_table(B, [x, y]))",
    "term_to_integer([1, 0, 1])": "term_to_integer([1, 0, 1])",
    "dimacs.load('1 -2\\n3')": "dimacs_load('1 -2\\n3')",
    # round 16A
    "conjuncts(x & y & z)": "conjuncts(B3)",
    "PropKB(x | y).ask(y)": "KB1.ask(y)",
    "PropKB(x | y).tell(x & y)": "KB1.tell(B)",
    "find_pure_symbol_int_repr({1, 2, 3}, ...)": "find_pure_symbol_int_repr({1, 2, 3}, CLI)",
    "unit_propagate_int_repr([...], 1)": "unit_propagate_int_repr(CLI, 1)",
    "dpll([x | y, ~x | z], [x, y, z], {})": "dpll_expr(CL, [x, y, z], {})",
    "to_int_repr([x | y, ~x | z], [x, y, z])": "to_int_repr(CL, xyz)",
    "ANFform([x, y], [0, 1, 1, 1])": "ANFform([x, y], [0, 1, 1, 1])",
    "banded(4, {0: 1, 1: x})": "banded(4, {0: 1, 1: x})",
    "X.applyfunc(sin)": "XM.applyfunc(sin)",
    # round 17A: raw host operators and borrowed structural dense calls
    "ZZ.add saved bound method": "zz_add(2, 3)",
    "ZZ.sub(7, 3)": "ZZ.sub(7, 3)",
    "ZZ.mul(2, 3)": "ZZ.mul(2, 3)",
    "dmp_zero_p([], 0)": "dmp_zero_p([], 0)",
    "dmp_zero_p([[[]]], 2)": "dmp_zero_p([[[]]], 2)",
    "dmp_zero(2)": "dmp_zero(2)",
    "dmp_ground(3, 2)": "dmp_ground(3, 2)",
    "dmp_ground(0, 2)": "dmp_ground(0, 2)",
    "dmp_ground_p([[3]], None, 1)": "dmp_ground_p([[3]], None, 1)",
    "dmp_ground_LC([[1, 2], [3]], 1, ZZ)": "dmp_ground_LC([[1, 2], [3]], 1, ZZ)",
    "dmp_ground_TC([[1, 2], [3]], 1, ZZ)": "dmp_ground_TC([[1, 2], [3]], 1, ZZ)",
}


# These proofs cost hundreds of thousands to tens of millions of
# instructions per call. Keep the same warm, per-call measurement and
# repeat count, but do not run 140,000 proofs in an adapter budget check.
CALL_CAPS = {"x.equals(y)": 200, "f.is_constant()": 1000}
CALL_CAPS.update(
    {
        name: 100
        for name in CASES
        if name.startswith(("special:", "bridge:", "ring-gcd:"))
    }
)
CALL_CAPS["calibration: capped Python call"] = 100


def budget_units(results):
    """Match the calibration used to record the capped migration cases.

    A 100-call timeit batch has measurable fixed overhead. The new capped
    cases were recorded against a 100-call empty batch, so normalizing them
    against 20,000 empty calls would change the guard's units by about 50%.
    Older entries keep their original, full-count calibration unchanged.
    """
    normal = results["calibration: empty Python call"]
    capped = results["calibration: capped Python call"]
    return {
        name: value
        / (capped if name.startswith(("special:", "bridge:", "ring-gcd:")) else normal)
        for name, value in results.items()
    }


def instruction_counter():
    """Instructions retired by this process so far, or None."""
    if sys.platform != "darwin":
        return None
    import ctypes

    lib = ctypes.CDLL("/usr/lib/libproc.dylib")
    buf = ctypes.create_string_buffer(512)
    pid = os.getpid()

    def count():
        # RUSAGE_INFO_V4; `ri_instructions` is at byte 248
        if lib.proc_pid_rusage(pid, 4, buf) != 0:
            raise OSError("proc_pid_rusage")
        return int.from_bytes(buf.raw[248:256], "little")

    return count


def child(engine, number, repeat, only=None):
    if engine == "sympy":
        check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
    ns = {}
    package = "sympy_bela.sympy" if engine == "sympy_bela" else engine
    exec(SETUP.format(m=package), ns)  # noqa: S102 - the benchmark setup source
    count = instruction_counter()
    out = {}
    latency = {}
    for name, stmt in CASES.items():
        if only and only not in name and not name.startswith("calibration"):
            continue
        calls = min(number, CALL_CAPS.get(name, number))
        t = timeit.Timer(stmt, globals=ns)
        t.timeit(max(1, calls // 10))
        best = best_ns = float("inf")
        for _ in range(repeat):
            if count:
                a = count()
                seconds = t.timeit(calls)
                best = min(best, (count() - a) / calls)
            else:
                seconds = t.timeit(calls)
            best_ns = min(best_ns, seconds / calls * 1e9)
        out[name] = best if count else best_ns
        latency[name] = best_ns
    print(
        json.dumps(
            {"unit": "instr" if count else "ns", "results": out, "latency_ns": latency}
        )
    )


def run(engine, number, repeat, only=None):
    python = (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    proc = subprocess.run(
        [
            str(python),
            __file__,
            "--child",
            timing_module(engine),
            "--number",
            str(number),
            "--repeat",
            str(repeat),
            *(["--only", only] if only else []),
        ],
        cwd=ROOT,
        env=timing_env(engine, dict(os.environ, PYTHONHASHSEED="0")),
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    out = json.loads(proc.stdout)
    return out["unit"], out["results"], out["latency_ns"]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--number", type=int, default=20000)
    p.add_argument("--repeat", type=int, default=7)
    p.add_argument("--child", choices=("sympy", "sympy_bela"))
    p.add_argument("--only", help="run the cases whose name contains this text")
    p.add_argument(
        "--check", action="store_true", help="bela only, against the budget"
    )
    p.add_argument("--update", action="store_true", help="rewrite the budget")
    p.add_argument(
        "--loosen", action="store_true", help="with --update: allow raising entries"
    )
    args = p.parse_args()
    if args.child:
        child(args.child, args.number, args.repeat, args.only)
        return
    unit, rs, rs_ns = run("sympy_bela", args.number, args.repeat, args.only)
    calib = rs["calibration: empty Python call"]
    units = budget_units(rs)
    if args.check or args.update:
        budget = (
            json.loads(BUDGET.read_text(encoding="utf-8")) if BUDGET.exists() else {}
        )
        if args.update:
            new = dict(budget)
            for k, u in units.items():
                if k.startswith("calibration"):
                    continue
                want = round(u * 1.3, 1)
                if k not in new or args.loosen or want < new[k]:
                    new[k] = want
            BUDGET.write_text(
                json.dumps(new, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
                newline="\n",
            )
            print(f"wrote {BUDGET}")
            return
        bad = []
        print(f"calibration (empty Python call): {calib:.1f} {unit}")
        print(f"   units  budget  bela {unit:>5}  operation")
        for k, u in units.items():
            if k.startswith("calibration"):
                continue
            b = budget.get(k)
            flag = " OVER" if b is not None and u > b else ""
            if flag:
                bad.append(k)
            print(f"{u:8.1f} {b if b is not None else '-':>7} {rs[k]:11.1f}  {k}{flag}")
        if bad:
            print(f"{len(bad)} call(s) over budget: {', '.join(bad)}")
            sys.exit(1)
        return
    baselines = {
        e: run(e, args.number, args.repeat, args.only)[2] for e in SYMPY_ENGINES
    }
    print(
        "   bela ns   Python ns    FLINT ns  bela/best  operation (per call, warm minimum)"
    )
    for k in rs:
        p, f = (baselines[e][k] for e in SYMPY_ENGINES)
        print(
            f"{rs_ns[k]:11.1f} {p:11.1f} {f:11.1f} {rs_ns[k] / min(p, f):11.2f}x  {k}"
        )


if __name__ == "__main__":
    main()
