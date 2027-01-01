"""The remainder of a series is as small as its `O` says."""

import random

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


@pytest.mark.parametrize(
    "f",
    [
        x ** (1 + x),
        x ** (1 + 1 / s.log(x)),
        s.sin(x) ** s.cos(x),
        (x + x**2) ** (1 + x),
        s.sin(x) ** (2 + x),
        s.tan(x) ** (1 + s.sin(x)),
        s.exp(-s.sqrt(-s.log(x))),
        x + s.exp(-s.sqrt(-s.log(x))),
        s.exp(-1 / x),
    ],
)
def test_exponents_that_tend_to_minus_infinity(f):
    check(f, 3)


@pytest.mark.parametrize("f", [(x + x**2) ** a, s.sin(x) ** a, (x * s.sin(x)) ** a])
def test_symbolic_power(f):
    series = s.series(f, x, 0, 4)
    for value in (R(1, 2), R(7, 3)):
        g = s.lambdify(x, (f - series.removeO()).subs(a, value), "mpmath")
        with mp.workdps(60):
            assert abs(g(mp.mpf(10) ** -8)) < mp.mpf(10) ** (-8 * (4 + value) + 2)


def test_a_limit_through_a_fractional_series():
    f = (1 / (s.exp(s.sqrt(x)) - 1) - 1 / s.sqrt(x) + R(1, 2) - s.sqrt(x) / 12) / x
    assert s.limit(f, x, 0) == 0


@pytest.mark.parametrize(
    "f",
    [
        s.log(-3 - s.I * x**2),
        s.log(-3 + s.I * x**2),
        s.log(-2 - s.cos(x - s.I * x)),
        s.acosh(-2 - s.cos(x - s.I * x)),
        s.asinh(-2 * s.I + s.exp((1 + x**3) ** R(1, 3) - 1) - 1),
    ],
)
@pytest.mark.parametrize("n", [2, 3])
def test_side_of_a_branch_cut(f, n):
    check(f, n)


def composition(rng, depth):
    if depth == 0:
        return rng.choice([x, s.sqrt(x), x ** R(1, 3), 2 * x, x**2, x * s.sqrt(x)])
    u = composition(rng, depth - 1)
    v = composition(rng, 0)
    return rng.choice(
        [
            s.exp(u),
            s.sin(u),
            s.cos(u),
            s.log(1 + u),
            s.sqrt(1 + u),
            1 / (1 + u),
            u * s.exp(v),
            u + v,
            s.atan(u),
            s.sin(u) / v,
        ]
    )


@pytest.mark.parametrize("seed", range(30))
def test_random_compositions(seed):
    f = composition(random.Random(seed), 2)
    try:
        check(f, 2)
    except (NotImplementedError, s.PoleError):
        pass


@pytest.mark.parametrize(
    "f", [s.log(s.log(x)), s.log(x * s.log(x)), s.log(x + x * s.log(x))]
)
def test_no_variable_of_the_method_is_left(f):
    assert s.series(f, x, 0, 2).free_symbols == {x}


def test_too_many_terms_of_a_small_power():
    # Up to x**6 there are 6000 powers of x**(1/1000).
    with pytest.raises(NotImplementedError):
        s.series(s.exp(x ** R(1, 1000)), x, 0, 6)
