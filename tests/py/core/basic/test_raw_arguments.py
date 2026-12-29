"""`Basic.__new__` keeps the objects it is given: it converts nothing."""

import sympy_bela.sympy as sp


class Domain:
    """An object of another library whose conversion wraps the object."""

    def __init__(self, name):
        self.name = name

    def __eq__(self, other):
        return isinstance(other, Domain) and self.name == other.name

    def __hash__(self):
        return hash(self.name)

    def _sympy_(self):
        return Wrapper(self)


class Wrapper(sp.Set):
    def __new__(cls, domain):
        return sp.Basic.__new__(cls, domain)


def test_conversion_that_wraps_the_object():
    d = Domain("d")
    wrapped = sp.sympify(d)
    assert type(wrapped) is Wrapper
    assert wrapped.args == (d,)
    assert wrapped.args[0] is d
    assert sp.Basic(d).args[0] is d


def test_equality_is_that_of_the_objects():
    assert Wrapper(Domain("d")) == Wrapper(Domain("d"))
    assert hash(Wrapper(Domain("d"))) == hash(Wrapper(Domain("d")))
    assert Wrapper(Domain("d")) != Wrapper(Domain("e"))
    plain = object()
    assert sp.Basic(plain) == sp.Basic(plain)
    assert sp.Basic(plain) != sp.Basic(object())


def test_unhashable_object_is_itself():
    items = [1]
    kept = sp.Basic(items)
    assert kept.args[0] is items
    assert kept == sp.Basic(items)
    items.append(2)
    assert kept.args[0] == [1, 2]
