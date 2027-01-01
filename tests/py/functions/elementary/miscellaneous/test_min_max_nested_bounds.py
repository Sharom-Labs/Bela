"""A number in a `Min` behind a `Max` is no bound of the outer `Min`."""

from itertools import product

import pytest
from sympy_bela.sympy import Integer, Max, Min, Rational, symbols

x, y, z = symbols("x y z", real=True)


def test_min_keeps_an_argument_that_counts():
    e = Min(5, Max(x, Min(y, 3)), Max(4, z))
    for a, b, c in product([0, 2, 10], repeat=3):
        assert e.subs({x: a, y: b, z: c}) == min(5, max(a, min(b, 3)), max(4, c))


def test_max_keeps_an_argument_that_counts():
    e = Max(5, Min(x, Max(y, 7)), Min(6, z))
    for a, b, c in product([0, 6, 10], repeat=3):
        assert e.subs({x: a, y: b, z: c}) == max(5, min(a, max(b, 7)), min(6, c))


@pytest.mark.parametrize("number", [1, 2, 3])
def test_unevaluated_inside(number):
    # Min(1/2, x) is at most 1/2, so the Max is 1.
    held = Max(Integer(1), Min(Rational(1, 2), x), evaluate=False)
    assert Min(number, held).subs(x, 0) == 1
    assert Min(number, held).subs(x, 7) == 1
