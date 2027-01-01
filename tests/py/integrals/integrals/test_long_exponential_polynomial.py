"""`x**n*exp(a*x)` with a power so high that `lowergamma` isn't a written sum."""

import mpmath as mp
import pytest
import sympy_bela.sympy as s

x, a, b = s.symbols("x a b")


def lower_gamma(n, z):
    """The integral of `t**(n - 1)*exp(-t)` from 0 to `z`, by its series."""
    with mp.workdps(40):
        terms = lambda k: (
            (-1) ** int(k) * mp.mpf(z) ** (n + k) / (mp.factorial(k) * (n + k))
        )
        return mp.nsum(terms, [0, 60])


def derivative_error(F, f, point, **values):
    """The relative error of the derivative of `F` at `point`, with 150 digits."""
    values = {s.Symbol(k): v for k, v in values.items()}
    got = F.diff(x).subs({x: point, **values}).evalf(30, maxn=3000)
    want = f.subs({x: point, **values}).evalf(30, maxn=3000)
    return abs(complex(got / want) - 1)


@pytest.mark.parametrize(
    "f",
    [
        x**100 * s.exp(-x),
        x**100 * s.exp(-a * x),
        x**102 * (3 * x**2 - 2 * x + 1) * s.exp(a * x + b),
        x**100 * s.uppergamma(3, a * x),
    ],
)
def test_the_answer_is_short_and_has_the_right_derivative(f):
    F = s.integrate(f, x)
    assert not F.has(s.Integral)
    assert F.has(s.lowergamma)
    assert F.count_ops() < 120
    for point in (s.Rational(1, 5), s.Rational(7, 2), s.Rational(-3, 4)):
        for value in (s.Rational(17, 10), s.Rational(-9, 10), 1 + s.I):
            assert derivative_error(F, f, point, a=value, b=value / 3) < 1e-20


def test_double_precision_is_enough_near_zero():
    F = s.integrate(x**100 * s.exp(-x), x)
    assert abs(complex(F.subs(x, 0.2)) / complex(lower_gamma(101, 0.2)) - 1) < 1e-10


def test_a_rate_that_may_be_zero():
    F = s.integrate(x**100 * s.exp(a * x), x)
    assert F.subs(a, 0) == x**101 / 101
    nonzero = s.Symbol("r", nonzero=True)
    assert not s.integrate(x**100 * s.exp(nonzero * x), x).has(s.Piecewise)


def test_definite_integrals():
    f = x**100 * s.exp(-x)
    assert s.integrate(f, (x, 0, s.oo)) == s.factorial(100)
    got = s.integrate(f, (x, 0, 1)).evalf(20, maxn=3000)
    assert abs(complex(got) / complex(lower_gamma(101, 1)) - 1) < 1e-14


def test_lower_powers_keep_the_written_sum():
    assert not s.integrate(x**20 * s.exp(-x), x).has(s.lowergamma)
