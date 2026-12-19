"""Check the forced transformed chart in the original variable."""

import mpmath as mp
import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

from just.benchmarks.cas_suite.ode_verify import explicit_quadrature_residual


@pytest.mark.parametrize("chart", ["square_root", "square"])
def test_monomial_bessel_forcing(chart):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    if chart == "square_root":
        ode = 2 * x * y.diff(x, 2) + 2 * y.diff(x) + 2 * y - sr.sin(sr.sqrt(x))
    else:
        ode = y.diff(x, 2) + x**2 * y / 4 - sr.Symbol("amplitude") * sr.cos(x)
    answer = dsolve_native(ode, y)
    a, sol, f = [sp.sympify(sr.srepr(e)) for e in (ode, answer, y)]
    assert explicit_quadrature_residual(a, sol, f, sp)

    assert_numeric_residual(a, sol.rhs, f)


def assert_numeric_residual(ode, body, func):
    x = func.args[0]
    parameters = (body.free_symbols | ode.free_symbols) - {x}
    values = {p: i for i, p in enumerate(sorted(parameters, key=str), start=2)}
    body, ode = body.subs(values), ode.subs(values)

    # Cache each quadrature once per point; separately evaluate the original
    # ODE using the three candidate jets, not a simplified residual identity.
    derivatives = [sp.expand(body.diff(x, i)) for i in range(3)]
    integrals = sorted(
        set.union(*(expr.atoms(sp.Integral) for expr in derivatives)), key=str
    )
    assert integrals and all(item.limits == ((x,),) for item in integrals)
    slots = [sp.Dummy() for _ in integrals]
    integrands = [sp.lambdify(x, item.function, "mpmath") for item in integrals]
    substitutions = dict(zip(integrals, slots, strict=True))
    jets = [
        sp.lambdify((x, *slots), expr.xreplace(substitutions), "mpmath")
        for expr in derivatives
    ]
    arguments = [sp.Dummy() for _ in derivatives]
    original = ode.xreplace(
        dict(zip([func, func.diff(x), func.diff(x, 2)], arguments, strict=True))
    )
    evaluate = sp.lambdify((x, *arguments), original, "mpmath")
    with mp.workdps(45):
        for k in (4, 6, 7, 9, 12, 16):
            point = mp.mpf(k) / 8
            integrals_at_point = [mp.quad(g, [1, point]) for g in integrands]
            residual = evaluate(
                point, *(jet(point, *integrals_at_point) for jet in jets)
            )
            assert abs(residual) < mp.mpf("1e-38"), (point, residual)
