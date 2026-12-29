"""Rational domain elements and SageMath's numbers, without SageMath.

`tests/py/sage` runs the same conversions in SageMath itself.
"""

import sys
from fractions import Fraction
from types import ModuleType

import pytest
from sympy_bela.sympy import QQ, Integer


class ForeignInteger:
    def __init__(self, value):
        self.value = value

    def __index__(self):
        return self.value


@pytest.fixture
def rational_field(monkeypatch):
    package, everything = ModuleType("sage"), ModuleType("sage.all")
    everything.QQ = Fraction
    monkeypatch.setitem(sys.modules, "sage", package)
    monkeypatch.setitem(sys.modules, "sage.all", everything)


def test_hooks_pass_the_exact_value(rational_field):
    value = QQ(-(10**30) - 1, 7)
    exact = Fraction(-(10**30) - 1, 7)
    assert value._rational_() == exact
    assert value._mpfr_(lambda number: ("real", number)) == ("real", exact)
    assert value._real_mpfi_(lambda number: ("interval", number)) == ("interval", exact)


def test_integers_of_other_libraries():
    assert QQ(ForeignInteger(6), ForeignInteger(-4)) == QQ(-3, 2)
    assert QQ(ForeignInteger(5)) == QQ(5)
    assert QQ(2, ForeignInteger(6)) == QQ(1, 3)
    with pytest.raises(ZeroDivisionError):
        QQ(1, ForeignInteger(0))
    with pytest.raises(TypeError):
        QQ(object(), 3)


def test_symbolic_integers_stay_refused():
    with pytest.raises(TypeError):
        QQ(Integer(3), Integer(4))
