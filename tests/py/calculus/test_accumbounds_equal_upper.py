"""Intersection must include equal upper endpoints in either argument order."""

from itertools import combinations, product

import pytest
import sympy_bela.sympy as s

PAIRS = list(combinations(range(-2, 3), 2))


@pytest.mark.parametrize("kind", ["integer", "rational", "float"])
@pytest.mark.parametrize("left,right", product(PAIRS, repeat=2))
def test_intersection_matches_closed_interval_definition(kind, left, right):
    def convert(value):
        if kind == "rational":
            return s.Rational(value, 2)
        if kind == "float":
            return s.Float(value / 2)
        return s.Integer(value)

    a, b = (s.AccumBounds(*(convert(v) for v in ends)) for ends in (left, right))
    lo, hi = max(left[0], right[0]), min(left[1], right[1])
    expected = s.S.EmptySet if lo > hi else s.AccumBounds(convert(lo), convert(hi))
    assert a.intersection(b) == expected
    assert b.intersection(a) == expected
