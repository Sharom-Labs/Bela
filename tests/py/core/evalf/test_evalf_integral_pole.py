"""An integral with a pole at a sample point has no value, and raises nothing."""

import pytest
from sympy_bela.sympy import Integral, N, Symbol

y = Symbol("y")


@pytest.mark.parametrize(
    "f, lower, upper",
    [(1 / y, -1, 1), (1 / y, 3, -3), (1 / y**2, -1, 1), (1 / (y * (y + 1)), 1, -3)],
)
def test_pole_in_the_middle(f, lower, upper):
    integral = Integral(f, (y, lower, upper))
    assert N(integral) == integral
    assert N(1 + integral).has(Integral)
    assert N(Integral(y, (y, 0, 1))) == 0.5
