"""The argument of a hypergeometric function has one value: a power in it
isn't combined with the power it is of."""

import pytest
from sympy_bela.sympy import (
    Rational,
    cbrt,
    expand_func,
    hyper,
    hyperexpand,
    simplify,
    sqrt,
    symbols,
)

x, y = symbols("x y")
half = Rational(1, 2)
POINTS = [{x: -half, y: -Rational(1, 3)}, {x: Rational(1, 5), y: Rational(2, 7)}]


@pytest.mark.parametrize("function", [simplify, hyperexpand, expand_func])
@pytest.mark.parametrize(
    "given",
    [
        hyper([1], [2], cbrt(x**2)),
        hyper([], [], sqrt(x**2)),
        hyper([half], [], sqrt(x**2) / 3),
        hyper([1], [2], sqrt(1 / x)),
        hyper([1], [2], sqrt(x * y)),
        hyper([1], [2], cbrt(-x)),
    ],
)
def test_the_value_stays(given, function):
    found = function(given)
    for point in POINTS:
        difference = found.subs(point).n(20) - given.subs(point).n(20)
        assert abs(difference) < 1e-15


def test_the_formula_is_found():
    assert hyperexpand(hyper([], [], sqrt(x**2))).func.__name__ == "exp"
    assert not hyperexpand(hyper([1], [2], cbrt(x**2))).has(hyper)
    p = symbols("p", positive=True)
    assert hyperexpand(hyper([], [], sqrt(p**2))) == hyperexpand(hyper([], [], p))
