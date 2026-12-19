"""A first-order ODE with Piecewise forcing must preserve all of its arms."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("native", [False, True])
@pytest.mark.parametrize("linear_left", [False, True])
def test_piecewise_forcing_retains_both_branches(native, linear_left):
    x = sr.Symbol("x")
    f = sr.Function("f")(x)
    # Use a real assumption on neither the argument nor the function.
    forcing = sr.Piecewise(
        (x if linear_left else 0, sr.Lt(x, 0)), (3 if linear_left else 1, True)
    )
    solve = dsolve_native if native else sr.dsolve
    answer = solve(f.diff(x) - forcing, f)
    f_ref, forcing_ref, answer_ref = (
        sp.sympify(sr.srepr(expr)) for expr in (f, forcing, answer)
    )
    x_ref = f_ref.args[0]
    assert answer_ref.lhs == f_ref
    assert len(answer_ref.free_symbols - {x_ref}) == 1
    slope = answer_ref.rhs.diff(x_ref)
    assert slope == forcing_ref
    # Both known counterexamples fail on the first arm, away from the jump.
    assert slope.subs(x_ref, -1) == (-1 if linear_left else 0)
    assert slope.subs(x_ref, 1) == (3 if linear_left else 1)
