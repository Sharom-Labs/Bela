"""Inequalities whose critical points are real roots written with radicals of
complex numbers (casus irreducibilis)."""

import pytest
from sympy_bela.sympy import Abs, FiniteSet, Interval, Rational, S, oo, solveset, symbols

x = symbols("x")

POINTS = [Rational(n, 7) for n in range(-40, 41)]


@pytest.mark.parametrize(
    "relation",
    [
        x**3 - 3 * x + 1 > Abs(x),
        (x - 2) / (1 - x) > x * Abs(x + 3),
        (-x - 2) / (x - 1) <= Abs(x**2 - x - 4),
        x**3 - 3 * x + 1 >= 0,
    ],
)
def test_membership_agrees_with_the_relation(relation):
    solution = solveset(relation, x, S.Reals)
    for point in POINTS:
        if point != 1:
            assert solution.contains(point) == relation.subs(x, point)


def test_real_roots_are_listed():
    f = x**3 - 4 * x + 1
    roots = solveset(f, x, S.Reals)
    assert isinstance(roots, FiniteSet)
    values = sorted(float(r) for r in roots)
    assert values == pytest.approx([-2.1149, 0.2541, 1.8608], abs=1e-4)
    assert len(solveset(f, x, Interval(0, oo))) == 2
    assert len(solveset(f, x, Interval(-1, 1))) == 1
