"""Derivatives of meijerg in a parameter."""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")


@pytest.mark.parametrize(
    "parameters",
    [
        ([[x], []], [[0], []]),
        ([[1, x], []], [[1], [0]]),
    ],
)
def test_no_part_is_dropped(parameters):
    # These derivatives have a polygamma function, which the rule for
    # G-functions doesn't give: log(2)*meijerg(...) is wrong.
    g = s.meijerg(*parameters, 2)
    assert s.diff(g, x) != s.log(2) * g
    assert s.diff(g, x).has(s.Derivative)


def test_expressible_derivative():
    # G = 2**x*exp(-2) for meijerg([[], []], [[x], []], 2).
    g = s.meijerg([[], []], [[x], []], 2)
    value = s.N(s.diff(g, x).subs(x, s.Rational(1, 3)))
    assert abs(value - mpmath.log(2) * mpmath.mpf(2) ** (mpmath.mpf(1) / 3) * mpmath.exp(-2)) < 1e-12
