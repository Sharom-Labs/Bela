"""The normalized Ei tail must retain its algebraic asymptotic terms."""

from math import factorial

import pytest
import sympy_bela.sympy as s


def expression(m):
    x = m.Symbol("x")
    return x, x * m.exp(-x) * m.Ei(x)


@pytest.mark.parametrize("n", [1, 2, 3, 4, 5, 6, 7])
def test_normalized_ei_series(n):
    x, f = expression(s)
    got = f.series(x, s.oo, n)
    assert got.removeO().expand() == sum(factorial(k) / x**k for k in range(n))
    assert got.getO() == s.Order(x ** (-n), (x, s.oo))


def test_negative_infinity_series_inverts_reciprocal_away_from_zero():
    x = s.Symbol("x")
    got = (s.exp(1 / x) / (1 + 6 / x)).series(x, -s.oo, 4)
    assert (
        got.removeO()
        == 1 - 5 / x + s.Rational(61, 2) / x**2 - s.Rational(1097, 6) / x**3
    )
    assert got.getO() == s.Order(x**-4, (x, -s.oo))


@pytest.mark.parametrize("method", [False, True], ids=["function", "method"])
def test_li_infinity_declines_a_power_series_on_the_wrong_scale(method):

    x = s.Symbol("x")
    f = s.li(x)
    with pytest.raises(NotImplementedError, match="inverse powers of log"):
        if method:
            f.series(x, s.oo, 2)
        else:
            s.series(f, x, s.oo, 2)
