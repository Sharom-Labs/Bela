"""Check the distributional residual and IVP in the original coordinate."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

from just.benchmarks.cas_suite.ode_distribution import impulse_residual


@pytest.mark.parametrize("p,q,event", [(0, 4, 0), (2, 1, 1), (-3, 2, 2)])
def test_native_causal_jump(p, q, event):
    x = sr.Symbol("x")
    f = sr.Function("f")(x)
    equation = f.diff(x, 2) + p * f.diff(x) + q * f - sr.DiracDelta(x - event)
    ics = {f.subs(x, 0): 1, sr.Subs(f.diff(x), x, 0): 0}
    solve = dsolve_native
    result = solve(equation, f, ics=ics)
    convert = lambda a: sp.sympify(sr.srepr(a))
    check = impulse_residual(
        convert(equation),
        convert(result),
        convert(f),
        {convert(k): v for k, v in ics.items()},
        sp,
    )
    assert check and check["verdict"] == "checked_distribution"


def test_dialect_impulse_at_initial_point_preserves_left_slope():
    x = sr.Symbol("x")
    f = sr.Function("f")(x)
    equation = f.diff(x, 2) + 4 * f - sr.DiracDelta(x)
    ics = {f.subs(x, 0): 1, sr.Subs(f.diff(x), x, 0): 0}
    solve = sr.dsolve
    result = solve(equation, f, ics=ics)
    convert = lambda a: sp.sympify(sr.srepr(a))
    check = impulse_residual(
        convert(equation),
        convert(result),
        convert(f),
        {convert(k): v for k, v in ics.items()},
        sp,
    )
    assert check and check["verdict"] == "checked_distribution"
