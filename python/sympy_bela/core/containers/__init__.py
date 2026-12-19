"""SymPy's ``sympy.core.containers``: ``Tuple``."""

from __future__ import annotations

from abc import update_abstractmethods as _update_abstractmethods
from collections import OrderedDict  # noqa: F401 - live binding read by native constructor
from collections.abc import MutableSet

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.containers as _c
from sympy_bela._sympy_bela.core.containers import tuple_wrapper  # noqa: F401
from sympy_bela.core.basic import Basic
from sympy_bela.core.sympify import sympify
from sympy_bela.kind import Kind


class Tuple(Basic):
    """An immutable sequence of expressions, as SymPy's ``Tuple``."""

    __slots__ = ()
    is_number = False  # not an expression

    __new__ = _c.tuple_new

    def __len__(self):
        return len(self.args)

    def __getitem__(self, i):
        return _c.tuple_getitem(self, i)

    def __iter__(self):
        return iter(self.args)

    def __contains__(self, item):
        return item in self.args

    def __add__(self, other):
        return _c.tuple_add(self, other, False)

    def __radd__(self, other):
        return _c.tuple_add(self, other, True)

    def __eq__(self, other):
        return _c.tuple_eq(self, other)

    def __ne__(self, other):
        return not self == other

    # As SymPy's: the hash of the Python tuple of the arguments, so that a
    # Tuple and the tuple it equals hash alike.
    def __hash__(self):
        return hash(self.args)

    def __lt__(self, other):
        return sympify(self.args < other.args)

    def __le__(self, other):
        return sympify(self.args <= other.args)

    def __mul__(self, other):
        return _c.tuple_mul(self, other)

    __rmul__ = __mul__

    def count(self, value):
        return self.args.count(value)


_r._native_install(Tuple, "Tuple")


class OrderedSet(MutableSet):
    """Insertion-ordered mutable set with caller-visible ordered mapping state."""


_r._native_install(OrderedSet, "OrderedSet")
_update_abstractmethods(OrderedSet)


class TupleKind(Kind):
    """The kind of a ``Tuple``: the kinds of its elements."""

    def __new__(cls, *args):
        obj = super().__new__(cls, *args)
        obj.element_kind = args
        return obj

    def __repr__(self):
        return f"TupleKind{self.element_kind}"


def __getattr__(name):
    # `Dict` is in sympy_bela.containers, which needs this module.
    if name == "Dict":
        from sympy_bela.containers import Dict

        return Dict
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.mod")
