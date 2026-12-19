"""Complement of finite sets with symbolic members: retained aliases and
exclusions until the symbols are known."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("point", [-1, 1])
def test_complement_retains_the_subtrahend_for_undecided_members(point):
    y = s.Symbol("y")
    result = s.Complement(s.FiniteSet(point, y), s.FiniteSet(y))
    assert result.subs(y, point) == s.S.EmptySet
    assert result.subs(y, s.I) == s.FiniteSet(point)
    assert s.Complement(s.FiniteSet(point, s.I), s.FiniteSet(s.I)) == s.FiniteSet(point)


def test_finite_difference_retains_exclusion_until_symbol_is_known():
    z = s.Symbol("z", real=True)
    result = s.Complement(s.FiniteSet(z, 3, 6), s.FiniteSet(6))
    assert result.subs(z, 6) == s.FiniteSet(3)
    assert result.subs(z, 7) == s.FiniteSet(3, 7)
