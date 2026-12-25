"""N of integrals of special functions over, up to, and beside their singular points."""

import mpmath
import pytest
from sympy_bela.sympy import (
    Chi,
    Ci,
    Ei,
    Integral,
    LambertW,
    N,
    Rational,
    Symbol,
    besselj,
    besselk,
    bessely,
    beta,
    digamma,
    elliptic_e,
    elliptic_k,
    exp,
    expint,
    factorial,
    gamma,
    harmonic,
    hyper,
    li,
    loggamma,
    nan,
    oo,
    pi,
    polygamma,
    polylog,
    uppergamma,
    zeta,
    zoo,
)

y = Symbol("y")
R = Rational
third = mpmath.mpf(1) / 3


def reference(f, point, lower, upper):
    """The integral of `f` split at `point`, over the distance from it."""
    with mpmath.workdps(130):
        p, a, b = (mpmath.mpf(str(N(e, 130))) for e in (point, lower, upper))
    with mpmath.workdps(40):
        total = mpmath.mpf(0)
        for side, width in ((-1, p - a), (1, b - p)):
            # With `t = u**2`, inverse square roots are smooth.
            def smooth(u, side=side):
                with mpmath.workdps(130):
                    return 2 * u * f(p + side * u * u)

            if width > 0:
                total += mpmath.quad(smooth, [0, mpmath.sqrt(width)])
        return complex(total)


INTEGRABLE = [
    (Ei(y), mpmath.ei, 0),
    (Ei(y) ** 2, lambda t: mpmath.ei(t) ** 2, 0),
    (Ci(y), mpmath.ci, 0),
    (Chi(y), mpmath.chi, 0),
    (expint(1, y), mpmath.e1, 0),
    (li(y), mpmath.li, 1),
    (loggamma(y), mpmath.loggamma, 0),
    (1 / gamma(y), mpmath.rgamma, 0),
    (gamma(y) * y, lambda t: mpmath.gamma(1 + t), 0),
    (zeta(y) * (y - 1), lambda t: mpmath.zeta(t) * (t - 1), 1),
    (uppergamma(0, y), lambda t: mpmath.gammainc(0, t), 0),
    (elliptic_k(y), mpmath.ellipk, 1),
    (elliptic_e(y), mpmath.ellipe, 1),
    (polylog(2, y), lambda t: mpmath.polylog(2, t), 1),
    (bessely(0, y), lambda t: mpmath.bessely(0, t), 0),
    (besselk(0, y), lambda t: mpmath.besselk(0, t), 0),
    (besselj(-R(1, 3), y), lambda t: mpmath.besselj(-third, t), 0),
    (LambertW(y), mpmath.lambertw, -exp(-1)),
]


@pytest.mark.parametrize("f, function, point", INTEGRABLE, ids=lambda v: str(v)[:24])
@pytest.mark.parametrize(
    "left, right", [(R(2, 5), R(1, 4)), (R(2, 5), 0), (0, R(1, 4))]
)
def test_integrable(f, function, point, left, right):
    lower, upper = point - left, point + right
    got = N(Integral(f, (y, lower, upper)))
    assert not got.has(Integral, oo, zoo, nan)
    assert abs(complex(got) - reference(function, point, lower, upper)) < 1e-13


@pytest.mark.parametrize(
    "f, point",
    [
        (zeta(y), 1),
        (zeta(y, 2), 1),
        (zeta(2, y), 0),
        (gamma(y), -1),
        (gamma(2 * y), -R(1, 2)),
        (beta(y, R(1, 2)), 0),
        (factorial(y), -1),
        (harmonic(y), -1),
        (digamma(y), 0),
        (polygamma(2, y), 0),
        (expint(0, y), 0),
        (Ei(y) / y, 0),
        (polylog(0, y), 1),
        (bessely(1, y), 0),
        (besselk(2, y), 0),
        (hyper((1, 2), (R(3, 2),), y), 1),
    ],
    ids=str,
)
@pytest.mark.parametrize(
    "left, right", [(R(2, 5), R(1, 4)), (R(2, 5), 0), (0, R(1, 4))]
)
def test_divergent(f, point, left, right):
    integral = Integral(f, (y, point - left, point + right))
    assert N(integral) == integral


@pytest.mark.parametrize(
    "f, value",
    [(Ei(-y), -1), (expint(1, y), 1), (besselk(0, y), pi / 2)],
    ids=str,
)
def test_to_infinity(f, value):
    assert abs(N(Integral(f, (y, 0, oo))) - N(value)) < 1e-13
