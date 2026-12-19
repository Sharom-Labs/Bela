"""The conserved-energy chart cannot start at a pole of its original force."""

import pytest
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

HINT = "2nd_nonlinear_autonomous_conserved"


@pytest.mark.parametrize("offset", [0, 2])
@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_held_autonomous_rejects_force_pole(offset, solve):
    x = sr.Symbol("x", real=True)
    y = sr.Function("y")(x)
    force = 1 / (y - offset)
    assert force.subs(y, offset) is sr.zoo
    ode = y.diff(x, 2) - force
    ics = {y.subs(x, 0): offset, y.diff(x).subs(x, 0): 0}
    kw = {"hint": HINT + "_Integral", "ics": ics}
    with pytest.raises(ValueError, match="force is undefined at the prescribed value"):
        solve(ode, y, **kw)


def test_native_eager_autonomous_still_solves_regular_data():
    x = sr.Symbol("x", real=True)
    y = sr.Function("y")(x)
    solve = dsolve_native
    ode = y.diff(x, 2) + 2
    ics = {y.subs(x, 0): 1, y.diff(x).subs(x, 0): 3}
    answer = solve(ode, y, hint=HINT, ics=ics)
    assert sr.Eq(y, 1 + 3 * x - x**2) in answer
