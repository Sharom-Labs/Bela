"""Laplace transforms with `algorithm="bela"`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import mpmath
import pytest

from tests.py.sage._support import FIELD, bela, close, number, same  # isort:skip
from sage.all import (
    QQ,
    SR,
    abs_symbolic,
    assume,
    bessel_J,
    cos,
    dirac_delta,
    erf,
    exp,
    function,
    gamma,
    heaviside,
    inverse_laplace,
    laplace,
    log,
    matrix,
    numerical_integral,
    oo,
    pi,
    sin,
    sqrt,
)
from sympy_bela.sage import ConversionError, to_bela, to_sage

s, t, a, x = SR.var("s, t, a, x")
f = function("f")
POINTS = [{"s": 2.7, "a": 0.6}, {"s": 3.1 + 1.9j, "a": 1.3}]


def integral_of(expression, frequency):
    """The defining integral, computed with numbers."""

    def integrand(time):
        value = complex(expression.subs({t: FIELD(time)}).n(100))
        return value * mpmath.exp(-frequency * time)

    return mpmath.quad(integrand, [0, 1, 2, 3, 5, 9, 16])


@pytest.mark.parametrize(
    ("original", "transform"),
    [
        (SR(7), 7 / s),
        (t**4 * exp(-3 * t), 24 / (s + 3) ** 5),
        (exp(-2 * t) * sin(5 * t), 5 / ((s + 2) ** 2 + 25)),
        (sqrt(t), sqrt(pi) / 2 / s ** (QQ(3) / 2)),
        (heaviside(t - 3), exp(-3 * s) / s),
        (dirac_delta(t), SR(1)),
        (dirac_delta(t - 4), exp(-4 * s)),
        (t * sin(a * t), 2 * a * s / (s**2 + a**2) ** 2),
    ],
)
def test_known_pairs(bela, original, transform):
    assert same(laplace(original, t, s, **bela), transform, POINTS)
    if a not in original.variables():
        back = inverse_laplace(transform, s, t, **bela)
        times = [{"t": 0.4}, {"t": 2.3}, {"t": 3.7}]
        if original.has(dirac_delta(SR.wild(0))):
            assert bool(back == original)
        else:
            assert same(back, original, times)


@pytest.mark.parametrize(
    "original",
    [
        log(t),
        erf(t),
        bessel_J(1, 3 * t),
        abs_symbolic(sin(t)),
        1 / (t + 2),
        exp(-(t**2)),
        t * heaviside(t - 2),
        sin(t) / t,
    ],
)
def test_the_defining_integral(bela, original):
    transform = laplace(original, t, s, **bela)
    for frequency in (3, 2.5 + 0.8j):
        expected = integral_of(original, frequency)
        assert close(number(transform, s=frequency), expected, 1e-5)


def test_conditions_on_parameters(bela):
    transform = laplace(t**a, t, s, **bela)
    assert close(number(transform, a=0.5, s=2), number(sqrt(pi) / 2 / sqrt(SR(8))))
    assert "laplace" in str(transform.subs(a=-2))
    step = laplace(heaviside(t - a), t, s, **bela)
    assert same(step.subs(a=2), exp(-2 * s) / s, POINTS)
    assert "laplace" in str(step.subs(a=-2))
    assume(a > 0)
    assert same(laplace(t**a, t, s, **bela), gamma(a + 1) / s ** (a + 1), POINTS)


def test_functions_without_a_formula(bela):
    for original in (gamma(t), exp(t**2), f(t)):
        assert bool(laplace(original, t, s, **bela) == laplace(original, t, s))
        assert "laplace" in str(laplace(original, t, s, **bela)) or original != gamma(t)
    change = laplace(f(t).diff(t), t, s, **bela)
    assert bool(change == s * laplace(f(t), t, s, **bela) - f(0))
    assert bool(inverse_laplace(change, s, t, **bela) == f(t).diff(t))
    assert str(inverse_laplace(f(s), s, t, **bela)) == "ilt(f(s), s, t)"


def test_the_start_of_an_inverse(bela):
    # No factor heaviside(t), but deltas and later steps.
    assert bool(inverse_laplace(1 / (s + 4), s, t, **bela) == exp(-4 * t))
    jump = inverse_laplace(s / (s + 4), s, t, **bela)
    assert bool(jump == dirac_delta(t) - 4 * exp(-4 * t))
    assert bool(inverse_laplace(s, s, t, **bela) == dirac_delta(t).diff(t))
    late = inverse_laplace(exp(-2 * s) / (s + 4), s, t, **bela)
    assert late.subs(t=1) == 0
    assert same(late, exp(-4 * (t - 2)), [{"t": 2.5}, {"t": 4}])


@pytest.mark.parametrize("image", [exp(2 * s), exp(5 * s) / (s + 1), gamma(s)])
def test_no_inverse_that_starts_at_zero(bela, image):
    assert "ilt" in str(inverse_laplace(image, s, t, **bela))


def test_powers_of_the_frequency(bela):
    for image, power in ((1 / (s * s**a), a), (1 / (s**a * sqrt(s)), a - QQ(1) / 2)):
        expected = t**power / gamma(power + 1)
        for extra in (0, 3 / s):
            found = inverse_laplace(image + extra, s, t, **bela)
            assert same(found, expected + (extra and 3), [{"t": 1.7, "a": 0.8}])


def test_no_jump_at_zero_is_lost(bela):
    assert str(inverse_laplace(s * f(s), s, t, **bela)).startswith("ilt(")
    # At a = 1, there is a dirac_delta(t) that the formula doesn't have.
    image = s / (s + 1) ** a
    found = inverse_laplace(image, s, t, **bela)
    assert str(found.subs(a=1)).startswith("ilt(")
    expected = (t ** (a - 1) * exp(-t) / gamma(a)).diff(t)
    assert same(found, expected, [{"t": 1.7, "a": 2.5}, {"t": 0.4, "a": 3}])


def test_what_is_assumed_about_the_time(bela):
    assume(t > 0)
    assert laplace(dirac_delta(t), t, s, **bela) == 1
    assert "dirac_delta" in str(inverse_laplace(s / (s + 1), s, t, **bela))


@pytest.mark.parametrize("transform", [laplace, inverse_laplace])
def test_forms_and_errors(bela, transform):
    assert transform(1, "t", "s", **bela).variables() in ((s,), ())
    mapped = transform((1 / t**0 / (t + 1)).function(t), t, s, **bela)
    assert mapped.arguments() == (t,)
    assert bool(transform(3 * t**0, t, s, "bela") == transform(3, t, s, **bela))
    for arguments in ((t, 3, s), (t, t, 3), (t, t, s + 1)):
        with pytest.raises(ValueError):
            transform(*arguments, **bela)
    for arguments in ((t, t, t), (t * s, t, s)):
        with pytest.raises(ValueError):
            transform(*arguments, **bela)
    with pytest.raises(ConversionError):
        transform(matrix([[t]]), t, s, **bela)


def test_no_transforms_of_parts(bela):
    """`1/t` alone has no transform, although `(1 - cos(t))/t` has one."""
    for expression in ((1 - cos(t)) / t, (exp(-t) - exp(-3 * t)) / t + t):
        found = laplace(expression, t, s, **bela)
        if "laplace" in str(found):
            assert found.operator() == laplace(f(t), t, s, **bela).operator()
        else:
            value, _ = numerical_integral(expression * exp(-2 * t), 0, oo)
            assert close(number(found, s=2), value, 1e-7)
    found = laplace(f(t) / t + t, t, s, **bela)
    assert bool(found - 1 / s**2 == laplace(f(t) / t, t, s, **bela))


def test_unevaluated_transforms_there_and_back():
    image, original = laplace(f(t), t, s), inverse_laplace(f(s), s, t)
    for expression in (
        image,
        image.diff(s),
        image.subs(s=s - a),
        original,
        dirac_delta(t).diff(t, 2),
        dirac_delta(t).diff(t).subs(t=3 * t - 1),
    ):
        assert bool(to_sage(to_bela(expression)) == expression)
    # The time is bound.
    assert [str(v) for v in to_bela(image).free_symbols] == ["s"]
    with pytest.raises(ConversionError):
        to_bela(image.diff(t))
