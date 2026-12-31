"""`factor` keeps the value of noncommutative expressions."""

import pytest
from sympy_bela.sympy import (
    combsimp,
    expand,
    factor,
    factor_nc,
    separatevars,
    symbols,
)

A, B, C = symbols("A B C", commutative=False)
x, y = symbols("x y")


@pytest.mark.parametrize("function", [factor, factor_nc, separatevars, combsimp])
@pytest.mark.parametrize(
    "expression",
    [
        A * B - B * A + 1 / A,
        A * B - B * A + 1 / (A + 1),
        x * A * B - x * B * A + A**-2,
        A * B + 1 / B - B * A,
    ],
)
def test_no_term_is_lost(function, expression):
    assert expand(function(expression) - expression) == 0


def test_powers_are_still_factored():
    assert factor(A**2 + A * B + B * A + B**2) == (A + B) ** 2
    assert factor(x * A**2 + x * A * B) == x * A * (A + B)
