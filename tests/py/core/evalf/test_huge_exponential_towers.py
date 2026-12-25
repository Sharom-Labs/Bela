"""Numeric evaluation of exponential towers ends, unevaluated past a size."""

import pytest
from sympy_bela.sympy import E, I, Rational, Symbol, atan, cos, exp, re, sin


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
