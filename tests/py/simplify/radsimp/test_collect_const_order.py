"""`collect_const` keeps the order of noncommutative factors."""

import pytest
from sympy_bela.sympy import Mul, collect_const, expand, sqrt, symbols

A, B = symbols("A B", commutative=False)


@pytest.mark.parametrize(
    "constant, rest",
    [(-1, A * B**2 * A + B * A**2 * B), (2, A * B * A + B * A * B), (sqrt(2), A * B * A + B)],
)
def test_the_order_stays(constant, rest):
    e = expand(constant * rest)
    found = collect_const(e)
    assert found == Mul(constant, rest, evaluate=False)
    assert expand(found) == e
