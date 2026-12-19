"""x**(p/q) is the principal power, which is not real for negative x."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.calculus.util import continuous_domain

x, a = s.symbols("x a")
R = s.Rational


@pytest.mark.parametrize(
    ("relation", "answer"),
    [
        (x ** R(1, 3) < 1, s.Interval.Ropen(0, 1)),
        (x ** R(2, 3) < 4, s.Interval.Ropen(0, 8)),
        (x ** R(1, 3) > -1, s.Interval(0, s.oo)),
        (x ** R(1, 3) <= -1, s.S.EmptySet),
        ((x - 2) ** R(1, 5) < 1, s.Interval.Ropen(2, 3)),
        (s.real_root(x, 3) < 1, s.Interval.open(-s.oo, 1)),
    ],
)
def test_inequality_of_a_rational_power(relation, answer):
    assert s.solveset(relation, x, s.S.Reals) == answer


@pytest.mark.parametrize(
    ("f", "answer"),
    [
        (x ** R(1, 3), s.Interval(0, s.oo)),
        (x ** R(-1, 3), s.Interval.open(0, s.oo)),
        (x**3, s.S.Reals),
        (a ** R(1, 3) * x, s.S.Reals),
    ],
)
def test_continuous_domain_of_a_rational_power(f, answer):
    assert continuous_domain(f, x, s.S.Reals) == answer
