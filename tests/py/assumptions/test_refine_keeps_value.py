"""refine(expr, facts) must keep the value of expr wherever the facts hold.

Each case samples points that satisfy the facts, edge values included,
and compares the refined expression with the original numerically.
"""

import itertools

import pytest
from sympy_bela.sympy import (
    Abs,
    N,
    Piecewise,
    Q,
    Rational,
    S,
    Symbol,
    im,
    pi,
    refine,
    sqrt,
)

x, y = Symbol("x"), Symbol("y")

REALS = [S(0), S(1), S(-1), S(-4), Rational(1, 2), -pi]

CASES = [
    # sqrt of a negative real is not real, so |sqrt(x)|**2 is |x|, not x.
    (Abs(sqrt(x)) ** 2, Q.real(x), {x: REALS}),
    (im(x**y), Q.real(x) & Q.positive(y), {x: REALS, y: [Rational(1, 2), S(1), S(2)]}),
]


def _value(e):
    return complex(N(e, 30))


@pytest.mark.parametrize("case", CASES, ids=lambda c: str(c[0]) + " | " + str(c[1]))
def test_refine_keeps_value_where_facts_hold(case):
    expr, facts, pools = case
    refined = refine(expr, facts)
    syms = list(pools)
    for values in itertools.product(*(pools[s] for s in syms)):
        point = dict(zip(syms, values))
        got, want = _value(refined.xreplace(point)), _value(expr.xreplace(point))
        assert abs(got - want) < 1e-20, (refined, point)


def test_refine_irrational_product_allows_zero_factor():
    # x = 0 gives 0*y = 0, which is rational.
    pw = Piecewise((1, Q.irrational(x * y)), (0, True))
    assert refine(pw, Q.integer(x) & Q.irrational(y)) != 1
