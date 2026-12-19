"""Do not discard the complex phase of the original separated integrand."""

import sympy as sp
import sympy_bela.sympy as sr

from just.benchmarks.cas_suite.ode_syntax import Constructor


def problem(s):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    return x, y, s.Eq(y.diff(x) - x * (y**2 - 1) ** s.Rational(2, 3), 0)


def test_hypergeometric_quadrature_preserves_the_original_principal_power():
    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    answer = Constructor(sp).candidate(sr.srepr(sr.dsolve(source, f)))
    assert answer.has(sp.Integral)
    slope = y.diff(x)
    implicit = (answer.lhs - answer.rhs).diff(x)
    assert sp.cancel(implicit.subs(slope, -(ode.lhs - slope))) == 0
