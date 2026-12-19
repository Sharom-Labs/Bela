"""The undivided ODE can exclude prescribed data at a singular anchor."""

import pytest
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("row", [10344, 15551, 22978, 22979, 23140])
def test_dsolve_rejects_data_forbidden_by_the_original_equation(row):
    def case(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        data = {y.subs(x, 0): {10344: 5, 15551: 2, 22978: 1, 22979: 2, 23140: 1}[row]}
        if row == 15551:
            ode = x**2 * y.diff(x, 2) - 4 * x * y.diff(x) + 6 * y
            data[y.diff(x).subs(x, 2)] = -1
        else:
            forcing = {10344: x, 22978: 0, 22979: 1, 23140: 3}[row]
            ode = x * y.diff(x) + y - forcing
        return x, y, ode, data

    _, f, source, conditions = case(sr)
    for solve in (sr.dsolve, dsolve_native):
        with pytest.raises(ValueError, match="inconsistent with the original ODE"):
            solve(source, f, ics=conditions)
