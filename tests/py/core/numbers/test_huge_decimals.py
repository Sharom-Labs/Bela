"""Decimals whose exact value is too large to store: their exponent has no limit."""

import pytest
from sympy_bela.sympy import (
    Float,
    Integer,
    Matrix,
    Mod,
    Rational,
    Rem,
    Symbol,
    ceiling,
    exp,
    floor,
    nsimplify,
    powdenest,
    sin,
    solve,
    sqrtdenest,
)

x = Symbol("x")

HUGE = exp(exp(Float(50)))  # an integer of 2**72 bits
STORED = Float(10) ** (10**12)  # below the limits of Python's integers
TINY = 1 / HUGE


@pytest.mark.parametrize("value", [HUGE, -HUGE, STORED])
@pytest.mark.parametrize(
    "to_integer", [int, floor, ceiling, round, Integer, Rational, lambda v: v // 3]
)
def test_an_integer_too_large_to_store_is_an_error(to_integer, value):
    with pytest.raises((OverflowError, MemoryError)):
        to_integer(value)


def test_the_integers_next_to_a_tiny_number_are_exact():
    assert (int(TINY), floor(TINY), ceiling(TINY)) == (0, 0, 1)
    assert Integer(TINY) == 0
    assert (int(-TINY), floor(-TINY), ceiling(-TINY)) == (0, -1, 0)


@pytest.mark.parametrize("value", [HUGE, STORED])
def test_a_remainder_stays_as_it_is(value):
    assert value % 3 == Mod(value, 3) == Mod(value, 3, evaluate=False)
    assert Rem(value, 3) == Rem(value, 3, evaluate=False)


@pytest.mark.parametrize("value", [HUGE, STORED, TINY])
def test_a_rewrite_as_a_fraction_leaves_the_number(value):
    assert nsimplify(value * x, rational=True) == value * x
    assert nsimplify(value * x + 0.5, rational=True) == value * x + Rational(1, 2)
    assert nsimplify(value * x, tolerance=0.01, rational=True) == value * x
    assert value == TINY or nsimplify(value) == value
    assert powdenest(x**value) == x**value
    assert sqrtdenest(value) == value


def test_other_functions_of_a_huge_number():
    assert sin(HUGE * x).has(HUGE)
    assert solve(HUGE * x - 1, x)[0].is_zero is False
    assert sorted([HUGE, STORED, TINY, -HUGE]) == [-HUGE, TINY, STORED, HUGE]
    assert HUGE != 2 * HUGE and hash(HUGE) == hash(exp(exp(Float(50))))
    with pytest.raises((OverflowError, MemoryError)):
        Matrix([[1, 2], [3, 4]]) ** HUGE


def test_a_tower_of_exponentials_with_a_number_for_x():
    tower = exp(exp(exp(3) * exp(exp(x + 6)))).subs(x, 1.0)
    assert tower.evalf().func == exp
    assert Mod(tower, 3).evalf().has(exp)
