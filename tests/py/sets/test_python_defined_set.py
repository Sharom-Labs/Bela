"""`in` for a set whose membership is defined in Python by `_contains`."""

import pytest
import sympy_bela.sympy as sp


class Odd(sp.Set):
    def __new__(cls):
        return sp.Basic.__new__(cls)

    def _contains(self, other):
        return other.is_odd if other.is_Integer else None


def test_membership():
    assert 3 in Odd()
    assert 4 not in Odd()
    assert Odd().contains(3) is sp.true


def test_undecided_membership():
    with pytest.raises(TypeError, match="did not evaluate to a bool: None"):
        sp.Symbol("x") in Odd()  # noqa: B015
