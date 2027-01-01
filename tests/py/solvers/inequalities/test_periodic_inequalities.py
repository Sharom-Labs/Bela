"""Periodic inequalities on a bounded domain cover the whole domain, not one period."""

import pytest
import sympy_bela.sympy as s
from hypothesis import example, given
from hypothesis import strategies as st

x = s.Symbol("x")

LHS = {
    "sin": s.sin(x),
    "cos": s.cos(x),
    "tan": s.tan(x),
    "sin**2 - 1/4": s.sin(x) ** 2 - s.Rational(1, 4),
}
OPS = {"<": s.Lt, "<=": s.Le, ">": s.Gt, ">=": s.Ge}


@given(
    lhs=st.sampled_from(sorted(LHS)),
    op=st.sampled_from(sorted(OPS)),
    start=st.integers(-6, 5),
    width=st.integers(1, 8),
)
@example(lhs="sin", op="<", start=-1, width=2)
@example(lhs="cos", op=">", start=-2, width=4)
@example(lhs="sin", op=">=", start=-4, width=4)
@example(lhs="tan", op=">", start=0, width=4)
@example(lhs="sin**2 - 1/4", op="<", start=-1, width=2)
def test_sampled_points_agree_with_the_inequality(lhs, op, start, width):
    rel = OPS[op](LHS[lhs], 0)
    domain = s.Interval(start, start + width)
    sol = s.solveset(rel, x, domain)
    for j in range(13):
        t = start + s.Rational(width * j, 12)
        assert bool(sol.contains(t)) == bool(rel.subs(x, t)), t


@pytest.mark.parametrize(
    ("rel", "domain", "expected"),
    [
        (s.sin(x) < 0, s.Interval(-1, 1), s.Interval.Ropen(-1, 0)),
        (s.cos(x) > 0, s.Interval(-2, 2), s.Interval.open(-s.pi / 2, s.pi / 2)),
        (
            s.sin(x) >= 0,
            s.Interval(-4, 0),
            s.Union(s.Interval(-4, -s.pi), s.FiniteSet(0)),
        ),
        # Only the poles inside of the domain are taken out.
        (s.tan(x) ** 2 + 1 >= 0, s.Interval(0, 1), s.Interval(0, 1)),
        (
            s.tan(x) ** 2 + 1 >= 0,
            s.Interval(0, 5),
            s.Interval(0, 5) - s.FiniteSet(s.pi / 2, 3 * s.pi / 2),
        ),
    ],
)
def test_bounded_domain_examples(rel, domain, expected):
    assert s.solveset(rel, x, domain) == expected


@pytest.mark.parametrize(
    ("rel", "period"),
    [
        (s.sin(x) > 0, 2 * s.pi),
        (s.cos(x) >= 0, 2 * s.pi),
        (s.tan(x) > 0, s.pi),
        (s.sin(x) < s.Rational(1, 2), 2 * s.pi),
    ],
)
def test_unbounded_domain_gives_the_union_of_all_periods(rel, period):
    """Over the reals the answer is every translate of one period's solution."""
    sol = s.solveset(rel, x, s.S.Reals)
    one_period, integers = sol.base_set.args
    assert integers == s.S.Integers
    t, n = sol.lamda.variables
    shift = s.simplify(sol.lamda.expr.subs({t: 0, n: 1}))
    assert s.simplify(shift - period) == 0 or s.simplify(shift + period) == 0
    for j in range(24):
        point = s.Rational(j, 4)
        if point < period:
            assert bool(one_period.contains(point)) == bool(rel.subs(x, point)), point


@pytest.mark.parametrize(
    "rel, pole, inside",
    [
        (1 / s.sin(x) ** 2 > 0, s.pi, s.pi / 2),
        (s.tan(x) ** 2 >= 0, s.pi / 2, s.pi),
        (s.sec(x) ** 2 > 0, s.pi / 2, s.pi),
    ],
)
def test_poles_solve_no_inequality(rel, pole, inside):
    for domain in (s.S.Reals, s.Interval(0, 10)):
        solutions = s.solveset(rel, x, domain)
        assert pole not in solutions
        assert inside in solutions


def test_reduced_inequality_leaves_out_the_poles():
    condition = s.reduce_inequalities(s.tan(x) ** 2 >= 0, x)
    assert condition.subs(x, s.pi / 2) == False
    assert condition.subs(x, s.pi) == True


def test_inequality_that_holds_everywhere():
    assert s.solveset(s.sin(x) > -2, x, s.S.Reals) == s.S.Reals


def test_an_interval_between_two_poles_is_inside_the_set_without_poles():
    defined = s.solveset(s.tan(x) ** 2 + 1 >= 0, x, s.S.Reals)
    assert s.Interval(0, 1).is_subset(defined) is True
    assert s.Interval.open(-s.pi / 2, s.pi / 2).is_subset(defined) is True
    assert s.Interval(0, 2).is_subset(defined) is not True
