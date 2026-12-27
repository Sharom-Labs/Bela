"""Limits and series at poles, branch points, and logarithmic points of
special functions."""

import pytest
from sympy_bela.sympy import (
    EulerGamma,
    I,
    Rational,
    S,
    besseli,
    besselj,
    bessely,
    cot,
    coth,
    csch,
    elliptic_e,
    elliptic_f,
    elliptic_k,
    exp,
    expint,
    hankel1,
    hyper,
    integrate,
    limit,
    log,
    oo,
    pi,
    sin,
    sqrt,
    symbols,
    tanh,
    uppergamma,
    yn,
)

x, z = symbols("x z")


@pytest.mark.parametrize(
    "function, point, expected",
    [
        (coth(x) - 1 / x, 0, 0),
        (csch(x) - 1 / x, 0, 0),
        ((x * coth(x) - 1) / x**2, 0, Rational(1, 3)),
        (coth(1 / x) - x, oo, 0),
        (coth(x) - cot(x), 0, 0),
        (tanh(x) - 1 / (x - I * pi / 2), I * pi / 2, 0),
        (bessely(1, x) + 2 / (pi * x), 0, 0),
        (bessely(2, x) + 4 / (pi * x**2), 0, -1 / pi),
        (elliptic_e(x), 1, 1),
        (elliptic_f(1, x), 0, 1),
        (hyper([1, 2], [4], x), 1, 3),
        (hyper([1, 1], [3], x), 1, 2),
        (hyper([S.Half, S.Half], [2], x), 1, 4 / pi),
        (hyper([1, 1, 1], [2, 2], x), 1, pi**2 / 6),
        (expint(2, x), 0, 1),
        (expint(3, x), 0, S.Half),
        ((expint(2, x) - 1) / (x * log(x)), 0, 1),
        (x * uppergamma(-1, x), 0, 1),
    ],
    ids=str,
)
def test_limit(function, point, expected):
    assert (limit(function, x, point) - expected).simplify() == 0


def test_elliptic_with_constant_amplitude():
    assert abs(limit(elliptic_f(1, x), x, 1).evalf() - 1.2261911708835170708) < 1e-12
    assert abs(limit(elliptic_e(1, x), x, 1).evalf() - sin(1).evalf()) < 1e-12


@pytest.mark.parametrize(
    "function",
    [
        coth(x),
        csch(x),
        besselj(-Rational(3, 2), x),
        bessely(0, x),
        bessely(1, x),
        bessely(2, x),
        hankel1(1, x),
        yn(1, x),
        expint(1, x),
        expint(2, x),
        expint(3, x),
        uppergamma(-1, x),
        uppergamma(-2, x),
        elliptic_k(1 - x),
        elliptic_e(1 - x),
        elliptic_f(1, x),
        elliptic_e(1, x),
        hyper([1, 2], [4], 1 - x),
        hyper([1, 1], [1], x),
        hyper([S.Half, S.Half], [2], 1 - x),
    ],
    ids=str,
)
@pytest.mark.parametrize("order", [1, 2, 3])
def test_series_error_is_of_the_order_given(function, order):
    terms = function.series(x, 0, order).removeO()
    # At h the error is C*h**order up to logarithms.
    errors = [
        abs((function - terms).evalf(40, subs={x: h}))
        for h in (S(1) / 10**4, S(1) / 10**6)
    ]
    assert errors[1] <= errors[0] * Rational(1, 100) ** order * 10 + Rational(1, 10**35)


@pytest.mark.parametrize(
    "bounds, expected", [((0, 1), 0.7965995992970531), ((-1, 0), 1.3179021514544039)]
)
def test_iterated_integral_over_a_logarithmic_point(bounds, expected):
    value = integrate(exp(-x * z), (x, 0, 1), (z, *bounds))
    assert abs(complex(value.evalf()) - expected) < 1e-10


@pytest.mark.parametrize("argument, end", [(x, oo), (2 * x + 1, oo), (-x, -oo)])
@pytest.mark.parametrize("order", [0, Rational(1, 3), 2])
def test_exponential_cancels_in_the_expansion_at_infinity(argument, end, order):
    scaled = besseli(order, argument) * exp(-argument)
    terms = scaled.series(x, end, 3)
    assert not terms.has(exp)
    at = 1000 if end == oo else -1000
    assert abs((terms.removeO() / scaled).evalf(subs={x: at}) - 1) < 1e-7
    assert limit(sqrt(argument) * scaled, x, end) == 1 / sqrt(2 * pi)


@pytest.mark.parametrize(
    "degree, constant", [(1, EulerGamma - 1), (2, Rational(3, 4) - EulerGamma / 2)]
)
def test_uppergamma_logarithmic_constant_has_no_spurious_branch_jump(degree, constant):
    if degree == 1:
        leading = 1 / x + log(x)
    else:
        leading = 1 / (2 * x**2) - 1 / x - log(x) / 2
    assert limit(uppergamma(-degree, x) - leading, x, 0) == constant


@pytest.mark.parametrize("scale,shift,power", [(1, 0, 1), (3, -2, 2), (2, 5, -1)])
def test_exponential_integral_retains_logarithmic_growth(scale, shift, power):
    import sympy_bela.sympy as s

    x = s.Symbol("x")
    # Ei(u) ~ exp(u)/u and log(u)/x tends to zero on this ray.
    assert s.limit(s.Ei(scale * x + shift) ** (s.Integer(power) / x), x, s.oo) == s.exp(
        scale * power
    )


@pytest.mark.parametrize(
    "scale,power,side,winding", [(1, 1, "-", 1), (-1, 2, "+", 1), (1, 2, "-", 0)]
)
def test_logarithmic_integral_follows_the_approach_to_zero(scale, power, side, winding):
    import sympy_bela.sympy as s

    x = s.Symbol("x")
    assert s.limit(s.li(scale * x**power), x, 0, side) == winding * s.I * s.pi


def test_negative_zeta_ray_is_not_replaced_by_a_trivial_zero():
    import sympy_bela.sympy as s

    x = s.Symbol("x")
    # At negative even integers zeta vanishes; at negative odd integers
    # it grows with alternating sign (Bernoulli numbers).
    assert isinstance(s.limit(s.zeta(-2 * x + 1) / (x + 1), x, s.oo), s.Limit)
