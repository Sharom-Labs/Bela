"""Conditions that `simplify` and `Piecewise` had no answer for but an error."""

import pytest
from sympy_bela.sympy import (
    And,
    Eq,
    Ge,
    Piecewise,
    Rational,
    S,
    Xor,
    expand,
    factor,
    simplify,
    sqrt,
    symbols,
)
from sympy_bela.sympy.logic.boolalg import to_anf

r, r2 = symbols("r r2", real=True)
x, y, z = symbols("x y z")


@pytest.mark.parametrize(
    "condition",
    [
        Xor(r**2 <= 1, r > 0),
        Xor(r**2 < 1, r > 0, r < Rational(1, 2)),
        Xor(And(r**2 <= 1, r > 0), r > Rational(1, 2)),
        And(r**2 <= 1, r > 0),
    ],
)
def test_the_normal_form_of_relations(condition):
    for given in (simplify(condition), condition.to_anf(), to_anf(condition)):
        for value in (-2, -1, 0, Rational(1, 3), Rational(1, 2), 1, 2):
            assert given.subs(r, value) == condition.subs(r, value)
    assert to_anf(r**2 <= 1) == (r**2 <= 1)


@pytest.mark.parametrize("function", [expand, factor, simplify])
@pytest.mark.parametrize("right", [sqrt(2) - 2 * r, 2 - 2 * r, sqrt(3) - r])
def test_an_equation_without_a_settled_form(function, right):
    given = Piecewise((r, Eq(r * (r - 1), right)), (3, True))
    found = function(given)
    (value, condition), (other, _) = found.args
    assert (value, other) == (r, 3)
    difference = condition.lhs - condition.rhs
    ratio = simplify(difference / (r * (r - 1) - right))
    assert ratio.is_number and ratio != 0


def test_a_comparison_that_kept_changing():
    given = Piecewise((x, Ge(x + 1 / x, z - x)), (y, True))
    for function in (expand, factor):
        found = function(given)
        for point in ({x: 1, z: 2}, {x: 1, z: 4}, {x: -2, z: -5}):
            point = {**point, y: 7}
            assert found.subs(point) == given.subs(point)


def test_a_bound_that_is_another_symbol():
    given = Piecewise((r, r <= 2), (r2, -r2 <= r), (r, True))
    found = simplify(given)
    for a in (-3, 0, 2, 3, 5):
        for b in (-6, -4, 0, 2, 4):
            assert found.subs({r: a, r2: b}) == given.subs({r: a, r2: b})
    assert found.has(S.true) or found == given
