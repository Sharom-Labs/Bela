"""`Basic.__new__` stores what it is given: no conversion, no copy.

SymPy's `Basic.__new__` only assigns the arguments (`core/basic.py`), so
sympifying them is the business of each subclass.
"""

import pytest
from sympy_bela import sympy as bela


class Convertible:
    """An object that every sympifying function would replace."""

    def __init__(self, number):
        self.number = number

    def _sympy_(self):
        return bela.Integer(self.number)


class Holder(bela.Basic):
    def __new__(cls, *arguments):
        return bela.Basic.__new__(cls, *arguments)


@pytest.mark.parametrize("make", [bela.Basic, Holder])
def test_convertible_object_is_kept(make):
    given = Convertible(4)
    assert bela.sympify(given) == 4
    held = make(given, bela.Symbol("u"))
    assert held.args[0] is given
    assert held.args == (given, bela.Symbol("u"))


@pytest.mark.parametrize("given", ["text", 3, 2.5, None, (1, "a"), frozenset({6})])
def test_plain_objects_are_not_sympified(given):
    [kept] = Holder(given).args
    assert type(kept) is type(given)
    assert kept == given


def test_equality_compares_the_kept_objects():
    given = Convertible(4)
    assert Holder(given) == Holder(given)
    assert Holder(given) != Holder(Convertible(4))
    assert hash(Holder(given)) == hash(Holder(given))
