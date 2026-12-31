"""Derivatives of integrals whose integrand has pieces that move."""

import sympy_bela.sympy as s

x, y = s.symbols("x y")
R = s.Rational


def test_the_derivative_sees_a_jump_that_moves():
    # The value is 2*sqrt(x) for 0 < x < 1.
    f = s.Integral(s.Piecewise((1, y**2 < x), (0, True)), (y, -1, 1))
    assert s.diff(f, x) != 0
    assert s.diff(f, x).has(s.Derivative)


def test_the_derivative_of_continuous_pieces():
    f = s.Integral(s.Piecewise((x - y, y < x), (0, True)), (y, 0, 1))
    slope = s.diff(f, x)
    assert not slope.has(s.Derivative)
    assert slope.subs(x, R(1, 3)).doit() == R(1, 3)


def test_the_variable_of_integration_moves_no_jump():
    f = s.Piecewise((2, x < 0), (1, True))
    for limit in (x, (x, 0, x)):
        assert s.diff(s.Integral(f, limit), x) == f
