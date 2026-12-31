"""The remainder of a series is as small as its `O` says."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x = s.Symbol("x", positive=True)
a = s.Symbol("a", positive=True)
R = s.Rational


def check(f, n):
    """The remainder shrinks like `x**n` up to logarithms and constants."""
    series = s.series(f, x, 0, n)
    g = s.lambdify(x, f, "mpmath")
    h = s.lambdify(x, series.removeO(), "mpmath")
    with mp.workdps(120):
        near, far = mp.mpf(10) ** -30, mp.mpf(10) ** -24
        small, large = abs(g(near) - h(near)), abs(g(far) - h(far))
        if series.has(s.O) or series == f:
            assert small <= max(large, mp.mpf(10) ** -100)
        if series.has(s.O):
            assert small < mp.mpf(10) ** (-30 * (n - 0.5) + 3), (f, series)
        else:
            assert small < mp.mpf(10) ** -90 * max(1, abs(g(near))), (f, series)


@pytest.mark.parametrize(
    "f",
    [
        1 / (1 - s.exp(s.sqrt(x))),
        1 / (s.exp(s.sqrt(x)) - 1),
        (1 + s.exp(s.sqrt(x))) ** 2,
        s.log(1 + s.exp(s.sqrt(x))),
        s.sqrt(1 + s.exp(x ** R(1, 3))),
        1 / (s.exp(s.sqrt(x)) + s.exp(-s.sqrt(x))),
        s.exp(1 + s.sqrt(x)),
        s.acos(1 - s.sqrt(x)),
        s.asin(1 - s.sqrt(x)),
        s.asec(1 + s.sqrt(x)),
        s.asech(1 - s.sqrt(x)),
        s.acos(1 - x ** R(1, 3)),
    ],
)
def test_fractional_powers(f):
    check(f, 2)


def test_a_limit_through_a_fractional_series():
    f = (1 / (s.exp(s.sqrt(x)) - 1) - 1 / s.sqrt(x) + R(1, 2) - s.sqrt(x) / 12) / x
    assert s.limit(f, x, 0) == 0
