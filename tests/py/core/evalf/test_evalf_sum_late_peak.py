"""Sums whose terms start small, peak late or cancel: the first small term
isn't the last, and the digits lost to cancellation are made up or left out.

References: the theta and cotangent closed forms, exp, and 60-digit sums in
mpmath.
"""

import pytest
from sympy_bela.sympy import (
    Float,
    Integral,
    Rational,
    Sum,
    Symbol,
    cos,
    exp,
    factorial,
    log,
    oo,
    pi,
    sin,
    sqrt,
)

k = Symbol("k")
x = Symbol("x")


def gaussian(center):
    return Sum(exp(-((k - center) ** 2)), (k, 1, oo))


@pytest.mark.parametrize("center", [10, 50, 200, 700])
def test_gaussian_peak(center):
    # sqrt(pi)*theta_3(0, exp(-pi**2)), whatever the center
    assert str(gaussian(center).evalf()) == "1.77263720482665"


@pytest.mark.parametrize("scale", [1, 40, 100])
def test_small_sums_keep_their_digits(scale):
    # Terms that all lie below the precision asked for still have a sum.
    s = Sum(exp(-(k**2) - scale), (k, 1, oo)).evalf()
    assert str(s) == str((Float("0.38631860241332607652", 30) * exp(-scale)).evalf(15))


@pytest.mark.parametrize(
    ("z", "reference"),
    [
        (1, "0.36787944117144232160"),
        (10, "4.5399929762484851536e-5"),
        (30, "9.3576229688401746049e-14"),
        (100, "3.7200759760208359630e-44"),
        (300, "5.1482002224120137812e-131"),
    ],
)
def test_alternating_exponential_series(z, reference):
    # Keep the original split powers: (-z)**k can reach a different sum path.
    value = Sum((-1) ** k * z**k / factorial(k), (k, 0, oo)).evalf()
    expected = Float(reference, 25)  # exp(-z), computed with 60-digit mpmath
    assert value.is_Float and abs(value - expected) < abs(expected) * Rational(5, 10**15)


def test_terms_that_start_below_the_precision():
    s = Sum(Rational(1, 10**40) * 100**k / factorial(k), (k, 0, oo))
    assert str(s.evalf()) == str((exp(100) / 10**40).evalf())


def test_a_sum_that_cancels_to_zero_claims_nothing():
    s = Sum((1 - k) / factorial(k), (k, 0, oo)).evalf()
    assert s == 0 or s._prec == 1


# pi*coth(pi) - im(digamma(c + I))
LORENTZ = {50: "3.13314950877114", 200: "3.14833561608351", 1000: "3.15234759510433"}


@pytest.mark.slow
@pytest.mark.parametrize("center", LORENTZ)
def test_sharp_peak_in_the_tail(center):
    # The integral of a peak this narrow differs from its sum in the third
    # digit, which no correction at the ends shows.
    s = Sum(1 / (1 + (k - center) ** 2), (k, 1, oo))
    assert str(s.evalf()) == LORENTZ[center]


SLOW_TAILS = [
    (1 / (k ** Rational(11, 10) + 1), "9.70407822506926"),
    (log(k) / k ** Rational(11, 10), "99.9281630757707"),
]


@pytest.mark.slow
@pytest.mark.parametrize("summand, digits", SLOW_TAILS, ids=["shifted", "log"])
def test_slow_algebraic_tail(summand, digits):
    assert str(Sum(summand, (k, 1, oo)).evalf()) == digits


@pytest.mark.slow
@pytest.mark.parametrize("start", [0, 1, 10**6, 10**14, 1000 * pi])
def test_singular_end_far_from_zero(start):
    right = Integral(1 / sqrt(x - start), (x, start, start + 1)).evalf()
    left = Integral(1 / sqrt(start + 1 - x), (x, start, start + 1)).evalf()
    assert str(right) == str(left) == "2.00000000000000"


def test_a_smooth_hump():
    s = Sum(k * exp(-k / 50), (k, 1, oo)).evalf()
    assert str(s) == str(
        (exp(Rational(-1, 50)) / (1 - exp(Rational(-1, 50))) ** 2).evalf()
    )


@pytest.mark.slow
@pytest.mark.parametrize("decay, frequency", [(1, 3), (5, 2), (10, 1)])
def test_an_oscillation_is_no_peak(decay, frequency):
    # q*sin(w)/(1 - 2*q*cos(w) + q**2) with q = exp(-1/decay)
    s = Sum(sin(frequency * k) * exp(-k / decay), (k, 1, oo)).evalf()
    q = exp(-Rational(1, decay))
    closed = q * sin(frequency) / (1 - 2 * q * cos(frequency) + q**2)
    assert s.is_Float
    assert abs(s - closed.evalf(30)) < abs(s) * Rational(1, 2) ** (s._prec - 3)
