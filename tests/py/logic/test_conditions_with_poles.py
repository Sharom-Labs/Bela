"""Conditions with a point where a side has no value."""

import pytest
from sympy_bela.sympy import (
    And,
    Or,
    Piecewise,
    Rational,
    piecewise_exclusive,
    simplify,
    sqrt,
    symbols,
)

x = symbols("x")
r = symbols("r", real=True)
POINTS = [Rational(n, 4) for n in range(-12, 13)]


@pytest.mark.parametrize(
    "condition",
    [
        And(1 / r < 2, r > -1),
        And(1 / x < 2, x < 1),
        And(1 / (r - 1) < 2, r < 5),
        And(r > 0, r**2 - r > -1),
        And(1 / r >= 2, r < Rational(1, 2) * sqrt(2)),
    ],
)
def test_conditions_with_poles(condition):
    simple = simplify(condition)
    (symbol,) = condition.free_symbols
    for p in POINTS:
        try:
            right = bool(condition.subs(symbol, p))
        except TypeError:  # 1/0 < 2 isn't true
            right = False
        assert bool(simple.subs(symbol, p)) == right, p


def test_exclusive_pieces_with_an_undefined_end():
    f = Piecewise((r, Or(r <= Rational(1, 2), r**2 - r <= -1)), (1, True))
    exclusive = piecewise_exclusive(f)
    assert [exclusive.subs(r, p) for p in POINTS] == [f.subs(r, p) for p in POINTS]
