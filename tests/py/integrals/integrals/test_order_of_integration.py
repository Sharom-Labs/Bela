"""Double integrals whose inner integral has no closed form."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x, y = s.symbols("x y")
p = s.Symbol("p", real=True)
H = s.Heaviside


@pytest.mark.parametrize(
    ("f", "limits", "value"),
    [
        # The area to the right of the parabola in the square.
        (H(x - y**2), ((y, -1, 1), (x, -1, 1)), s.Rational(4, 3)),
        (s.sign(x - y**2), ((y, -1, 1), (x, -1, 1)), -s.Rational(4, 3)),
        (s.Max(x, y**2), ((y, -1, 1), (x, -1, 1)), s.Rational(28, 15)),
        (
            s.Piecewise((1, y**2 < x), (0, True)),
            ((y, -1, 1), (x, -1, 1)),
            s.Rational(4, 3),
        ),
        (s.Abs(x - y), ((y, 0, 1), (x, 0, 1)), s.Rational(1, 3)),
        (
            s.Abs(s.sin(y) - x),
            ((y, 0, 1), (x, 0, 1)),
            s.cos(1) - s.sin(2) / 4,
        ),
    ],
)
def test_the_other_order(f, limits, value):
    assert s.simplify(s.integrate(f, *limits) - value) == 0


@pytest.mark.parametrize(
    ("f", "limits"),
    [
        (H(1 - x**2 - y**2), ((y, -1, 1), (x, -1, 1))),
        (s.Abs(s.exp(y) - x), ((y, 0, 1), (x, 0, 3))),
        (s.exp(-s.Abs(x - y)), ((y, 0, s.oo), (x, 0, 2))),
    ],
)
def test_no_variable_of_integration_is_left(f, limits):
    value = s.integrate(f, *limits)
    assert not value.free_symbols


def test_orders_with_different_values_are_not_exchanged():
    f = (x**2 - y**2) / (x**2 + y**2) ** 2
    assert s.integrate(f, (y, 0, 1), (x, 0, 1)) == s.pi / 4
    assert s.integrate(f, (x, 0, 1), (y, 0, 1)) == -s.pi / 4


@pytest.mark.parametrize(
    "f", [s.Abs(s.sin(y) - p), s.Abs(s.sin(p + y)), H(p - y**2), s.Max(p, s.cos(y))]
)
def test_the_parameter_stays_outside_of_the_condition(f):
    value = s.integrate(f, (y, 0, 1))
    assert y not in value.free_symbols
    for at in (s.Rational(1, 3), s.Rational(-1, 2), 2):
        g = s.lambdify(y, f.subs(p, at), "mpmath")
        expected = mp.quad(g, mp.linspace(0, 1, 200))
        assert abs(s.N(value.subs(p, at).doit()) - expected) < 5e-3


def test_a_sum_keeps_its_index():
    n, k = s.symbols("n k", integer=True)
    f = s.Sum(s.Piecewise((1, n < k), (2, True)), (n, 0, 5))
    assert n not in s.simplify(x * f).free_symbols
    assert s.simplify(x * f).subs(k, 2).doit() == 10 * x
    g = s.Sum(s.Piecewise((1, n < x), (0, True)), (n, 0, 5))
    value = s.integrate(g, (x, 0, 3))
    assert n not in value.free_symbols
    assert value.doit() == 6
