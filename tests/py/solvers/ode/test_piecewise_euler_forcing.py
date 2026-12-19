"""The positive Cauchy–Euler chart must not erase other forcing branches."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("left", [0, 2])
def test_piecewise_forcing_keeps_both_half_lines(left):
    x = s.Symbol("x")
    f = s.Function("f")(x)
    forcing = s.Piecewise((left, x < 0), (1, True))
    eq = f.diff(x) - forcing
    assert (
        "nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients"
        not in s.classify_ode(eq, f)
    )
    derivative = s.dsolve(eq, f).rhs.diff(x)
    assert derivative.subs(x, -1) == left
    assert derivative.subs(x, 1) == 1
