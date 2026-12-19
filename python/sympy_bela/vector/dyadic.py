"""Dyadics: the outer products of base vectors, their scalar multiples and
sums, and the zero dyadic."""

from sympy_bela.core import AtomicExpr

from ._glue import _r, bind, new
from .basisdependent import (
    BasisDependent,
    BasisDependentAdd,
    BasisDependentMul,
    BasisDependentZero,
)

__all__ = ["BaseDyadic", "Dyadic", "DyadicAdd", "DyadicMul", "DyadicZero"]


class Dyadic(BasisDependent):
    """The base class of dyadics (second-order tensors). Users don't make
    instances of it or of its subclasses directly."""

    __slots__ = ()
    _op_priority = 13.0

    def __and__(self, other):
        return self.dot(other)

    def __xor__(self, other):
        return self.cross(other)


class BaseDyadic(Dyadic, AtomicExpr):
    """The outer product of two base vectors: ``C.i | C.j``."""

    __slots__ = ()

    def __new__(cls, vector1, vector2):
        return new(cls, vector1, vector2)


bind(BaseDyadic, props="_pretty_form _latex_form")


class DyadicAdd(BasisDependentAdd, Dyadic):
    """A sum of dyadics."""

    __slots__ = ()


class DyadicMul(BasisDependentMul, Dyadic):
    """A scalar times a base dyadic."""

    __slots__ = ()


bind(DyadicMul, props="base_dyadic measure_number")


class DyadicZero(BasisDependentZero, Dyadic):
    """The zero dyadic."""

    __slots__ = ()
    _op_priority = 13.1


bind(DyadicZero, props="_pretty_form _latex_form")
_r._register_more(
    {c.__name__: c for c in (BaseDyadic, DyadicAdd, DyadicMul, DyadicZero)}
)
Dyadic.zero = DyadicZero()
Dyadic._add_func = DyadicAdd

_r._native_install(Dyadic, "Dyadic")
