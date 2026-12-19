"""LambertW series and limits about a nonzero argument limit use the Taylor
expansion at that point, not the series of W about z = 0 (T0451 F25)."""

import mpmath
import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("z0", [1, 2, s.Rational(1, 2), s.E])
def test_series_coefficients_match_mpmath_taylor(z0):
    x = s.Symbol("x")
    ser = s.series(s.LambertW(z0 + x), x, 0, 3).removeO()
    with mpmath.workdps(30):
        expected = mpmath.taylor(mpmath.lambertw, mpmath.mpf(str(s.N(z0, 30))), 2)
    for k, want in enumerate(expected):
        got = s.N(ser.coeff(x, k), 25)
        assert abs(float(got) - float(want)) < 1e-12, (z0, k, got, want)


def test_difference_quotient_limit_is_the_derivative():
    x = s.Symbol("x")
    got = s.limit((s.LambertW(1 + x) - s.LambertW(1)) / x, x, 0)
    w = mpmath.lambertw(1)
    want = w / (1 + w)
    assert abs(float(s.N(got, 25)) - float(want)) < 1e-12


def test_order_one_series_keeps_the_constant_term():
    x = s.Symbol("x")
    assert s.series(s.LambertW(1 + x), x, 0, 1) == s.LambertW(1) + s.O(x)


def test_series_about_zero_argument_is_unchanged():
    x = s.Symbol("x")
    expected = x - x**2 + 3 * x**3 / 2 + s.O(x**4)
    assert s.series(s.LambertW(x), x, 0, 4) == expected


def test_branch_point_series_declines_instead_of_infinite_coefficients():
    x = s.Symbol("x")
    try:
        r = s.series(s.LambertW(-s.exp(-1) + x), x, 0, 2)
    except (s.PoleError, NotImplementedError):
        return
    assert not r.has(s.zoo, s.nan, s.oo, -s.oo)
