"""`solveset` over the reals takes logarithms of the positive members only."""

import itertools

import pytest
from sympy_bela.sympy import (
    Abs,
    Rational,
    S,
    acos,
    cos,
    exp,
    log,
    pi,
    sin,
    solveset,
    symbols,
    tan,
)

x = symbols("x")


@pytest.mark.parametrize(
    "equation, members",
    [
        (sin(exp(x)), [log(pi), log(2 * pi), log(7 * pi)]),
        (sin(exp(-x)), [-log(pi), -log(2 * pi)]),
        (sin(2**x), [log(pi) / log(2), log(2 * pi) / log(2)]),
        (cos(exp(x)) - Rational(1, 3), [log(acos(Rational(1, 3)))]),
        (tan(exp(x)), [log(pi), log(2 * pi)]),
    ],
)
def test_every_member_is_real(equation, members):
    found = solveset(equation, x, S.Reals)
    for member in members:
        assert found.contains(member) == True
    for part in found.args if found.is_Union else (found,):
        for value in itertools.islice(iter(part), 5):
            assert value.is_finite and value.is_real
            assert abs(equation.subs(x, value).n()) < 1e-10


def test_every_value_of_a_power_of_a_negative_number():
    assert solveset(Abs((-2) ** x - 10) - 6, x, S.Reals) == {2, 4}
