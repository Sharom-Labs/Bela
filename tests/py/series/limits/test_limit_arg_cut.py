"""One-sided limits of principal phase must stay on the approached bank."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("center, order", [(0, 1), (2, 3), (0, 2)])
def test_principal_phase_uses_the_side_of_the_cut(center, order):
    x = s.Symbol("x", real=True)
    e = s.arg(-1 + s.I * (x - center) ** order)
    assert s.limit(e, x, center, dir="-") == (-1) ** order * s.pi
    assert s.limit(e, x, center, dir="+") == s.pi


def test_principal_phase_declines_when_the_two_sides_disagree():
    x = s.Symbol("x", real=True)
    e = s.arg(-1 + s.I * x)
    assert s.limit(e, x, 0, dir="+-") == s.Limit(e, x, 0, dir="+-")


def test_principal_phase_retains_the_varying_term_in_a_quotient():
    x = s.Symbol("x", real=True)
    # For x<0, the phase is -pi - atan(x), not the constant -pi.
    assert s.limit((s.arg(-1 + s.I * x) + s.pi) / x, x, 0, dir="-") == -1
