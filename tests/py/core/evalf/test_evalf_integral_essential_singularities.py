"""N of an integral with an essential singularity ends soon, with a right value or none."""

import time

import mpmath
import pytest
from sympy_bela.sympy import (
    Integral,
    N,
    Rational,
    Symbol,
    cosh,
    erf,
    exp,
    expint,
    factorial,
    gamma,
    hyper,
    im,
    pi,
    polylog,
    re,
    sin,
    sinh,
    sqrt,
)

y = Symbol("y")
R = Rational
# Processor seconds: about one here, more on a slower machine.
LIMIT = 5


def evaluated(f, lower, upper):
    start = time.process_time()
    value = N(Integral(f, (y, lower, upper)))
    assert time.process_time() - start < LIMIT
    return value


@pytest.mark.parametrize(
    "f, lower, upper",
    [
        (exp(1 / y), -1, 1),
        (exp(1 / y**2), -1, 1),
        (exp(-1 / y), -1, 1),
        (exp(1 / y), 0, 1),
        (exp(1 / (y - sqrt(2))), 1, 2),
        (exp(exp(1 / y)), -1, 1),
        (sinh(1 / y), 0, 1),
        (sinh(1 / y), -1, 1),
        (cosh(1 / y), -1, 1),
        (gamma(1 / y), -1, 1),
        (factorial(1 / y), 0, 1),
        (y ** (1 / y), -1, 1),
        (sin(1 / y) * exp(1 / y), -1, 1),
    ],
    ids=str,
)
def test_divergent(f, lower, upper):
    assert evaluated(f, lower, upper) == Integral(f, (y, lower, upper))


@pytest.mark.parametrize(
    "f, lower, upper, value",
    [
        # By parts, with u = 1/y.
        (exp(-1 / y**2), -1, 1, 2 * exp(-1) - 2 * sqrt(pi) * (1 - erf(1))),
        (exp(-1 / y), 0, 1, expint(2, 1)),
        (exp(1 / y), -1, 0, expint(2, 1)),
    ],
    ids=str,
)
def test_convergent(f, lower, upper, value):
    assert abs(evaluated(f, lower, upper) - N(value)) < 1e-13


def test_parts_that_cancel_leave_no_digit():
    # An odd integrand, and each part has one digit only.
    f = sin(1 / y)
    assert evaluated(f, -1, 1) == Integral(f, (y, -1, 1))


def test_power():
    want = mpmath.quad(lambda t: t ** (1 / t), [0, 1])
    assert abs(evaluated(y ** (1 / y), 0, 1) - want) < 1e-13


@pytest.mark.parametrize(
    "f", [polylog(R(1, 2), y), hyper((1, 2), (R(5, 2),), y)], ids=str
)
def test_slow_functions_end(f):
    evaluated(f, 1, R(29, 20))


def test_polylog_beside_its_singular_point():
    value = evaluated(polylog(R(1, 2), y), 1, R(29, 20))
    # On the cut im(Li_s(y)) = -pi*log(y)**(s - 1)/gamma(s); y = exp(v**2).
    end = mpmath.sqrt(mpmath.log(1.45))
    want = (
        -2 * mpmath.sqrt(mpmath.pi) * mpmath.quad(lambda v: mpmath.exp(v * v), [0, end])
    )
    assert abs(im(value) - want) < 1e-13
    # From a quadrature of 2*u*Li_s(1 + u**2).
    assert abs(re(value) + 0.675892179285736) < 1e-13
