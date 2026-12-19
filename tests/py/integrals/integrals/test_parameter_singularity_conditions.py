"""A singularity of the antiderivative at a parameter-dependent point gives a
conditional answer: F(b) - F(a) while the point stays outside the interval,
the unevaluated integral otherwise (T0451 F9 follow-up)."""

import mpmath as mp
import pytest
import sympy_bela.sympy as s


def test_reciprocal_shift_is_conditional():
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1))
    assert isinstance(r, s.Piecewise)
    assert r.args[-1].expr.has(s.Integral)


@pytest.mark.parametrize("value", [2, s.Rational(1, 3), -3, s.Rational(-3, 2)])
def test_value_outside_matches_numerics(value):
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1)).subs(y, value)
    assert not r.has(s.Integral)
    with mp.workdps(30):
        c = mp.mpf(str(s.N(value, 30)))
        want = mp.quad(lambda t: 1 / (t + c), [0, 1])
    assert abs(complex(s.N(r, 30)) - complex(want)) < 1e-12


def test_value_inside_stays_unevaluated():
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1)).subs(y, s.Rational(-1, 2))
    assert r.has(s.Integral)
