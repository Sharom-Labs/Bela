"""No finite complex zero of |exp(1/z²)|; the pole is not a solution."""

import pytest
import sympy_bela.sympy as s
from mpmath.ctx_mp import MPContext


def test_original_error_and_complete_empty_solution_set():
    x = s.Symbol("x")
    expression = s.Abs(s.exp(x**-2))
    assert expression.subs(x, 0) is s.nan
    assert s.solve(expression, x) == []
    # Complete domain argument (not a claim established by samples): for
    # every finite z!=0, w=1/z² is finite, and |exp(w)|=exp(Re(w))>0.
    # The only pole is excluded above; no finite complex zero remains.


@pytest.mark.parametrize("real,imaginary", [(1, 0), (-2, 0), (0, 1), (1, 1), (2, -1)])
def test_absolute_exponential_identity_on_both_half_planes(real, imaginary):
    mp = MPContext()
    mp.dps = 80
    z = mp.mpc(real, imaginary)
    positive = mp.exp(mp.re(1 / z**2))
    assert positive > 0
    assert mp.almosteq(abs(mp.exp(1 / z**2)), positive)
    x = s.Symbol("x")
    expression = s.Abs(s.exp(x**-2))
    actual = expression.subs(x, s.Integer(real) + s.I * imaginary).evalf(65)
    assert abs(mp.mpf(str(actual)) - positive) < mp.mpf("1e-60")


def test_nonzero_right_hand_side_keeps_real_solutions():
    x = s.Symbol("x", real=True)
    assert s.solve(s.Abs(s.exp(x)) - 1, x) == [0]
    assert s.solve(s.Abs(s.exp(x**-2)) - s.exp(1), x) == [-1, 1]
