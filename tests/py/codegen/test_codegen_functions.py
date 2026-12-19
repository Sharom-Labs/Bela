"""The functions of sympy.codegen (cfunctions, numpy_nodes, scipy_nodes,
fnodes) against SymPy: evaluation, derivatives, expand_func, rewrites,
assumptions, evalf and simplify."""

import pytest
from codegen_cases import check

PRELUDE = """
from {M}.codegen.cfunctions import *
from {M}.codegen.numpy_nodes import logaddexp, logaddexp2, minimum, maximum
from {M}.codegen.scipy_nodes import cosm1, powm1
from {M}.codegen.fnodes import isign, dsign, cmplx, kind, merge, FFunction, F95Function
x, y, z = symbols('x y z')
r = Symbol('r', real=True)
p = Symbol('p', positive=True)
"""

CASES = [
    "expm1(0), expm1(x), expm1(log(2)), expm1(I*pi)",
    "expm1(x).expand(func=True), expm1(x).rewrite('tractable'), expm1(x).rewrite(exp)",
    "expm1(r).is_real, expm1(r).is_finite, expm1(x).is_real",
    "expm1(1e-10).evalf(), expm1(Rational(1, 3)).evalf(30), expm1(I).evalf()",
    "log1p(0), log1p(x), log1p(Rational(1, 2)), log1p(I), log1p(pi), log1p(Float('0.3'))",
    "log1p(x).expand(func=True), log1p(x).rewrite(log), log1p(x).rewrite('tractable')",
    "log1p(p).is_positive, log1p(r).is_positive, log1p(Symbol('z', zero=True)).is_zero",
    "log1p(pi).evalf(), log1p(Rational(1, 10**30)).evalf(20)",
    "exp2(2), exp2(x), exp2(x).expand(func=True), exp2(x).rewrite(Pow), exp2(42*x).diff(x)",
    "log2(8), log2(pi), log2(2**x), log2(x).expand(func=True), log2(x).rewrite(log)",
    "log2(42*x).diff(x), log2(3).evalf(), log2(x).evalf(subs={x: 3})",
    "fma(x, y, z), fma(x, y, z).expand(func=True), fma(17*x, 42*y, 101*z).diff(x), fma(x, y, z).diff(z)",
    "fma(x, y, z).rewrite('tractable')",
    "log10(x).expand(func=True), log10(100), log10(10**x), log10(42*x).diff(x), log10(Rational(1, 3)).evalf()",
    "Sqrt(x).expand(func=True), Sqrt(x).rewrite(Pow), Sqrt(42*x).diff(x), Sqrt(4), Sqrt(3).evalf()",
    "hypot(x, y).expand(func=True), hypot(17*x, 42*y).diff(x), hypot(1, 2).evalf()",
    "hypot(x, y).rewrite(Pow)",
    "str(expm1(x) + log1p(y)), srepr(Sqrt(x)), latex(log2(x))",
    "logaddexp(x, y), logaddexp(y, x), logaddexp(x, y).diff(x), logaddexp(x, y).rewrite(log)",
    "logaddexp(1, 2).evalf(), logaddexp2(1, 2).evalf()",
    "logaddexp2(x, y).diff(y), logaddexp2(x, y).rewrite(log)",
    "logaddexp2(log(2)/log(2), 1).simplify()",
    "minimum(x, y, z), maximum(x, 1).rewrite(Max), minimum(x, y).rewrite(Min)",
    "cosm1(x).diff(x), cosm1(pi).rewrite(cos), cosm1(pi/2).simplify(), cosm1(3.14).simplify()",
    "cosm1(Rational(1, 3)).evalf()",
    "powm1(x, y).diff(x), powm1(x, y).diff(y), powm1(x, 1/log(x)).rewrite(Pow), powm1(x, 1/log(x)).simplify()",
    "powm1(2, Rational(1, 3)).evalf()",
    "isign(1, x), dsign(1, x), cmplx(x, y), kind(x), merge(1, 2, Eq(x, 0))",
    "FFunction('f'), F95Function(x, y)",
    "isign(1, x).diff(x)",
    "expm1(x).func, log1p.nargs, fma.nargs, minimum.nargs",
    "expm1(x).subs(x, 0), log1p(x).subs(x, 1)",
    "expm1(1, 2)",
    "[log1p(v) for v in (0, 1, 2, -1, 8, 100, Rational(1, 2), Float('0.25'), x, 2**x, 10**x, oo, -oo, nan, zoo, I, pi)]",
    "[log2(v) for v in (0, 1, 2, -1, 8, 100, Rational(1, 2), Float('0.25'), x, 2**x, 10**x, oo, -oo, nan, zoo, I, pi)]",
    "[log10(v) for v in (0, 1, 2, -1, 8, 100, Rational(1, 2), Float('0.25'), x, 2**x, 10**x, oo, -oo, nan, zoo, I, pi)]",
    "[isnan(v) for v in (0, 1, 2, -1, 8, 100, Rational(1, 2), Float('0.25'), x, 2**x, 10**x, oo, -oo, nan, zoo, I, pi)]",
    "[isinf(v) for v in (0, 1, 2, -1, 8, 100, Rational(1, 2), Float('0.25'), x, 2**x, 10**x, oo, -oo, nan, zoo, I, pi)]",
    "[fma(x, y, z).fdiff(i) for i in (1, 2, 3, True, 1.0, 2.0, 3.0)]",
    "fma(x, y, z).fdiff(0)",
    "fma(x, y, z).fdiff(4)",
    "hypot(x, y).fdiff(1), hypot(x, y).fdiff(2), hypot(x, y).fdiff(True)",
    "hypot(x, y).fdiff(3)",
    "hypot(x, y).fdiff(None)",
    "hypot(x, y).fdiff(1.0)",
    "hypot(x, y).fdiff(False)",
    "Cbrt(x).fdiff()",
]


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    check(sympy_reference, "codegen-functions", PRELUDE, expr)
