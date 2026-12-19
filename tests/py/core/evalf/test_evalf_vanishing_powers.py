"""A power too small to represent is no MemoryError: it counts as a value
without an accurate digit, in sums, integrals and comparisons."""

import pytest
from sympy_bela.sympy import (
    E,
    Ei,
    Float,
    Integer,
    Integral,
    Rational,
    Sum,
    Symbol,
    atan2,
    besselj,
    besselk,
    cos,
    cosh,
    cot,
    csch,
    digamma,
    elliptic_k,
    erfc,
    exp,
    gamma,
    log,
    loggamma,
    oo,
    pi,
    sign,
    uppergamma,
)

FAR = Integer(10) ** 14
x = Symbol("x")
k = Symbol("k")

VANISHING = [
    exp(-exp(FAR)),
    3 * exp(-exp(FAR)),
    Rational(1, 2) ** exp(FAR),
    Rational(9, 10) ** exp(FAR),
    pi ** -exp(FAR),
    Integral(exp(-exp(x)), (x, FAR, FAR + 1)),
    Sum(exp(-exp(k)), (k, FAR, oo)),
    Sum(exp(-exp(k)), (k, FAR, FAR + 5)),
]


@pytest.mark.parametrize("tiny", VANISHING, ids=str)
def test_vanishing_value_shows_no_digits(tiny):
    value = tiny.evalf()
    assert value._prec == 1
    assert abs(value) < Rational(1, 10**1000)


@pytest.mark.parametrize("tiny", VANISHING, ids=str)
def test_vanishing_value_beside_a_number(tiny):
    assert str((2 + tiny).evalf()) == "2.00000000000000"
    assert 2 + tiny > 1


def test_the_order_of_two_vanishing_values_is_not_guessed():
    difference = exp(-exp(FAR)) - exp(-exp(FAR + 1))
    assert difference.is_positive is not False
    assert sign(difference) != -1
    assert exp(-exp(FAR)) > 0


TWO = exp(-exp(FAR)) + exp(-exp(FAR + 1))


@pytest.mark.parametrize(
    "f",
    [
        log,
        loggamma,
        gamma,
        digamma,
        cot,
        csch,
        Ei,
        lambda t: besselk(0, t),
        lambda t: 1 / log(t),
        lambda t: atan2(t, t**2),
        lambda t: t ** Rational(1, 2**60),
        lambda t: (-t) ** Rational(1, 2**60),
    ],
)
def test_a_function_of_the_unknown_size_claims_no_digit(f):
    # The value follows from the size of the argument, which isn't known.
    value = f(TWO).evalf()
    assert all(digits._prec == 1 for digits in value.atoms(Float))


def test_a_function_that_is_flat_there_is_known():
    for f, at_zero in [
        (cos, "1.00000000000000"),
        (cosh, "1.00000000000000"),
        (erfc, "1.00000000000000"),
        (lambda t: besselj(0, t), "1.00000000000000"),
        (lambda t: uppergamma(2, t), "1.00000000000000"),
        (lambda t: gamma(3 + t), "2.00000000000000"),
        (lambda t: elliptic_k(t), "1.57079632679490"),
    ]:
        assert str(f(TWO).evalf()) == at_zero


# Values from mpmath with 40 digits, summed or integrated to 10**-35.
NESTED = [
    (Sum(exp(-exp(k)), (k, 1, oo)), "0.0666060167268223"),
    (Sum(exp(-exp(k**2)), (k, 1, oo)), "0.0659880358453125"),
    (Sum(exp(-exp(exp(k))), (k, 1, oo)), "2.62172738946135e-7"),
    (Sum(1 / (1 + exp(exp(k))), (k, 1, oo)), "0.0625207666343313"),
    (Integral(exp(-exp(x)), (x, 0, FAR)), "0.219383934395520"),
    (Integral(exp(-exp(x)), (x, -1, oo)), "0.759415796768330"),
]


@pytest.mark.parametrize("e, digits", NESTED, ids=lambda v: str(v)[:40])
def test_nested_exponentials(e, digits):
    assert str(e.evalf()) == digits


def test_a_value_too_large_to_represent_is_still_an_error():
    with pytest.raises(MemoryError):
        (E ** exp(FAR)).evalf()


@pytest.mark.parametrize(
    "integrand", [1 / cosh(exp(x)), 1 / (1 + exp(exp(x)))], ids=["cosh", "exp"]
)
def test_an_integrand_out_of_range_leaves_the_integral(integrand):
    # Evaluating it at every node took minutes, without a way to interrupt.
    integral = Integral(integrand, (x, 0, oo))
    assert integral.evalf() == integral
