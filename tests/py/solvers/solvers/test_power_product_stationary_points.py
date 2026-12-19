"""Stationary points of power products without a giant auxiliary polynomial."""

from decimal import Decimal

import pytest
from sympy_bela.sympy import (
    FiniteSet,
    Float,
    Mul,
    Rational,
    S,
    Symbol,
    diff,
    solve,
    solveset,
)
from hypothesis import given
from hypothesis import strategies as st
from mpmath import mp

x = Symbol("x")


@given(a=st.integers(1, 5), b=st.integers(1, 5), n=st.integers(1, 8))
def test_positive_quadratic_power_product_has_one_real_stationary_point(a, b, n):
    f = (1 + a * x**2) ** Rational(n, 10**9 + 7) * (1 + b * x**2) ** Rational(2, 3)
    # Each positive-factor derivative has the sign of x, so there is exactly one zero.
    assert solveset(diff(f, x), x, domain=S.Reals) == FiniteSet(0)


def test_large_integer_power_retains_the_zero_base_root_but_not_the_pole():
    n = 2**26 + 1
    derivative = diff((x - 1) ** n * (x + 1) ** Rational(1, 2), x)
    # Away from the boundary the linear equation is n*(x+1) + (x-1)/2 = 0.
    # x=1 is another zero of the derivative; x=-1 is a pole.
    assert solveset(derivative, x, domain=S.Reals) == FiniteSet(
        1, Rational(1 - 2 * n, 1 + 2 * n)
    )


@given(
    a=st.integers(1, 5),
    b=st.integers(1, 5),
    p=st.integers(2, 8),
    q=st.integers(2, 8),
)
def test_floating_powers_have_a_stationary_point_in_the_positive_interval(a, b, p, q):
    left, right = Float(f"0.{p}"), Float(f"0.{q}")
    derivative = diff((1 + a * x) ** left * (1 - b * x) ** right, x)
    (root,) = solve(derivative, x)
    with mp.workdps(50):
        point = mp.mpf(str(root))
        assert -mp.mpf(1) / a < point < mp.mpf(1) / b
        assert abs(
            mp.diff(
                lambda t: (
                    (1 + a * t) ** (mp.mpf(p) / 10) * (1 - b * t) ** (mp.mpf(q) / 10)
                ),
                point,
            )
        ) < mp.mpf("1e-13")


@pytest.mark.timeout(2)
@pytest.mark.parametrize("as_set", [False, True], ids=["solve", "solveset"])
def test_decimal_products_find_the_original_stationary_point(as_set):
    # q79059305: retain the post's operation order, including the zero
    # frequency. Combining each slope in Decimal before constructing the
    # term would instead round at a different point.
    one = Decimal(1)
    growth = Decimal("1.0828567056280801")
    rate = Decimal("0.0005")
    bins = (-1, 0, 1)
    exponents = (
        Decimal("0.454861111111111104943205418749130330979824066162109375"),
        Decimal(0),
        Decimal("0.545138888888888839545643349993042647838592529296875"),
    )
    terms = [
        ((one + (growth**i - one) * x - (growth**i + one) * rate * x) / one) ** e
        for i, e in zip(bins, exponents, strict=True)
    ]
    derivative = diff(Mul(*terms), x)
    (root,) = (
        solveset(derivative, x, domain=S.Reals) if as_set else solve(derivative, x)
    )
    with mp.workdps(50):
        g, r = mp.mpf(str(growth)), mp.mpf(str(rate))
        a, b = (g**i - 1 - (g**i + 1) * r for i in (-1, 1))
        p, q = (mp.mpf(str(exponents[i])) for i in (0, 2))
        point = mp.mpf(str(root))
        assert 1 + a * point > 0 and 1 + b * point > 0
        assert abs(
            mp.diff(lambda t: (1 + a * t) ** p * (1 + b * t) ** q, point)
        ) < mp.mpf("1e-14")
