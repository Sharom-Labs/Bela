"""#30885: every interval endpoint is checked against the original condition."""

import itertools
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as s


def test_all_original_univariate_endpoint_assertions():
    x = s.Symbol("x")
    assert s.simplify(~((x > 2) & (x < 5))) == (x <= 2) | (x >= 5)
    assert s.simplify(~((x >= 2) & (x <= 5))) == (x < 2) | (x > 5)
    assert s.simplify(~((x >= 2) & (x < 5))) == (x < 2) | (x >= 5)
    assert s.simplify(~((x > 2) & (x <= 5))) == (x <= 2) | (x > 5)
    expr = ~((x > 2) & (x < 4)) & ~((x > 5) & (x < 7))
    res = s.simplify(expr)
    for v in range(9):
        assert res.subs(x, v) == expr.subs(x, v)
    oldx = sympy.Symbol("x")
    old = sympy.simplify(~((oldx > 2) & (oldx < 5)))
    assert old == (oldx < 2) | (oldx >= 5)
    assert old.subs(oldx, 2) is sympy.false  # Original excluded endpoint bug.


@pytest.mark.parametrize(
    "a,b",
    [
        (Fraction(2), Fraction(5)),
        (Fraction(-5), Fraction(-2)),
        (Fraction(0), Fraction(1)),
        (Fraction(-3, 2), Fraction(7, 3)),
    ],
)
@pytest.mark.parametrize(
    "open_left,open_right", list(itertools.product([False, True], repeat=2))
)
def test_complements_against_independent_rational_truth_table(
    a, b, open_left, open_right
):
    x = s.Symbol("x")

    def convert(q):
        return s.Rational(q.numerator, q.denominator)

    lo, hi = convert(a), convert(b)
    lower = x > lo if open_left else x >= lo
    upper = x < hi if open_right else x <= hi
    result = s.simplify(~(lower & upper))
    expected = (x <= lo if open_left else x < lo) | (x >= hi if open_right else x > hi)
    assert result == expected
    for v in [a - 1, a, (a + b) / 2, b, b + 1]:
        # Python Fraction comparisons are independent of the symbolic engine.
        inside = (v > a if open_left else v >= a) and (v < b if open_right else v <= b)
        assert result.subs(x, convert(v)) is (s.false if inside else s.true)


def test_disconnected_components_keep_every_boundary():
    x = s.Symbol("x")
    original = ~((x > 2) & (x < 4)) & ~((x > 5) & (x < 7))
    result = s.simplify(original)
    for v in range(-2, 11):
        expected = not (2 < v < 4) and not (5 < v < 7)
        assert result.subs(x, v) is (s.true if expected else s.false)


@pytest.mark.parametrize("offset", [s.Integer(-3), s.Integer(0), s.Rational(7, 3)])
def test_piecewise_exclusive_consequential_endpoint_forms(offset):
    x = s.Symbol("coordinate")
    original = s.Piecewise(
        (1, (x > offset) & (x < offset + 2)),
        (2, x > offset + 1),
        (3, True),
    )
    actual = s.piecewise_exclusive(original)
    for delta, expected in [
        (-1, 3),
        (0, 3),
        (1, 1),
        (s.Rational(3, 2), 1),
        (2, 2),
        (3, 2),
    ]:
        point = offset + delta
        assert original.subs(x, point) == expected
        assert actual.subs(x, point) == expected
        assert (
            sum(condition.subs(x, point) is s.true for _, condition in actual.args) == 1
        )
