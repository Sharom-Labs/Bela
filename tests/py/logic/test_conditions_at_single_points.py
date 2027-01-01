"""Simplified conditions keep single points, and points without a value."""

import pytest
from sympy_bela.sympy import (
    Abs,
    And,
    Eq,
    Ne,
    Not,
    Or,
    Piecewise,
    Rational,
    simplify,
    symbols,
)

x = symbols("x")
r = symbols("r", real=True)
POINTS = [Rational(n, 4) for n in range(-12, 13)]


@pytest.mark.parametrize(
    ("condition", "right"),
    [
        (And(r**2 <= 0, r < 1), Eq(r, 0)),
        (And(x**2 <= 0, x < 1), Eq(x, 0)),
        (And(Abs(r - 1) <= 0, r > 0), Eq(r, 1)),
        (And(Abs(r - 1) <= 0, r > 2), False),
        (Not(And(r**2 <= 0, r < 1)), Ne(r, 0)),
        (Not(And(x**2 <= 0, x < 1)), Ne(x, 0)),
        (Not(And((r - 1) ** 2 <= 0, r < 2)), Ne(r, 1)),
    ],
)
def test_a_single_point_stays(condition, right):
    assert simplify(condition) == right


def test_a_single_point_next_to_an_interval():
    condition = And(r**2 * (r - 1) >= 0, r < 3)
    assert simplify(condition).as_set() == Or(Eq(r, 0), And(r >= 1, r < 3)).as_set()


@pytest.mark.parametrize(
    "pairs",
    [
        [(5, r**2 <= 0), (r + 1, True)],
        [(2, Abs(r - 1) <= 0), (r, True)],
        [(2, Abs(x - 1) <= 0), (x, True)],
        [(1, r**2 * (r - 1) >= 0), (r, True)],
    ],
)
def test_the_value_of_a_piecewise_at_a_single_point(pairs):
    f = Piecewise(*pairs)
    simple = simplify(f)
    (symbol,) = f.free_symbols
    assert [simple.subs(symbol, p) for p in POINTS] == [
        f.subs(symbol, p) for p in POINTS
    ]
