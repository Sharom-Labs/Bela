"""Numeric evaluation of exponential towers ends, unevaluated past a size."""

import pytest
from sympy_bela.sympy import (
    E,
    Float,
    I,
    Pow,
    Rational,
    Symbol,
    atan,
    cos,
    exp,
    re,
    sin,
    tan,
    tanh,
)


def tower(height):
    value = E
    for _ in range(height - 1):
        value = exp(value)
    return value


@pytest.mark.parametrize("function", (exp, sin, cos))
@pytest.mark.parametrize("height", (4, 5, 6))
def test_function_of_a_tower_ends(function, height):
    assert function(tower(height)).evalf().has(function)


def test_small_towers_have_values():
    assert exp(tower(2)).evalf().is_Float
    assert exp(tower(3)).evalf().is_Float
    assert abs(sin(tower(3)).evalf()) <= 1


def test_nested_atan2_rewrites_without_error():
    y = Symbol("y")
    value = re((y ** Rational(3, 2)) ** Rational(1, 3))
    rewritten = value.rewrite(atan)
    point = 2 + 3 * I
    assert abs((rewritten - value).subs(y, point).evalf()) < 1e-10


@pytest.mark.parametrize("function", (exp, cos, sin, tan, lambda z: tanh(I * z)))
def test_argument_reduction_of_huge_float_can_decline(function):
    # A short mantissa with a large binary exponent. The input itself does
    # not need millions of bits; reducing its angle or exponent does.
    value = Float((0, 1, 2**21, 1))
    result = function(value)
    assert result.evalf() == result


def test_exponential_power_with_a_huge_imaginary_exponent_can_decline():
    value = Pow(E, I * Float((0, 1, 2**21, 1)), evaluate=False)
    assert value.evalf() == value
