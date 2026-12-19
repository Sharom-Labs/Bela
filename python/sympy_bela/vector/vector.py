"""Vectors: the base vectors of a coordinate system, their scalar
multiples and sums, the zero vector, and the products of vectors."""

from sympy_bela.core import AtomicExpr, Expr, sympify

from ._glue import _r, bind
from .basisdependent import (
    BasisDependent,
    BasisDependentAdd,
    BasisDependentMul,
    BasisDependentZero,
)
from .kind import VectorKind

__all__ = [
    "BaseVector",
    "Cross",
    "Dot",
    "Vector",
    "VectorAdd",
    "VectorMul",
    "VectorZero",
    "cross",
    "dot",
]


class Vector(BasisDependent):
    """The base class of vectors. Users don't make instances of it or of
    its subclasses directly."""

    __slots__ = ()
    is_scalar = False
    is_Vector = True
    _op_priority = 12.0
    kind = VectorKind()

    def __and__(self, other):
        return self.dot(other)

    def __xor__(self, other):
        return self.cross(other)

    def __or__(self, other):
        return self.outer(other)


bind(
    Vector,
    "dot",
    "_projections",
)


class BaseVector(Vector, AtomicExpr):
    """A base vector of a coordinate system: ``C.i`` is
    ``BaseVector(0, C)``."""

    __slots__ = ()

    def __new__(cls, index, system, pretty_str=None, latex_str=None):
        return _r._vec_new("BaseVector", index, system)


bind(BaseVector, props="system _system _id _name _pretty_form _latex_form")


class VectorAdd(BasisDependentAdd, Vector):
    """A sum of vectors."""

    __slots__ = ()


class VectorMul(BasisDependentMul, Vector):
    """A scalar times a base vector."""

    __slots__ = ()


bind(VectorMul, props="base_vector measure_number")


class VectorZero(BasisDependentZero, Vector):
    """The zero vector."""

    __slots__ = ()
    _op_priority = 12.1


bind(VectorZero, props="_pretty_form _latex_form")


class Cross(Vector):
    """An unevaluated cross product: ``Cross(v1, v2).doit()`` is
    ``cross(v1, v2)``; ``Cross(v2, v1)`` is ``-Cross(v1, v2)``."""

    __slots__ = ()

    def __new__(cls, expr1, expr2):
        return _r._vec_new("Cross", sympify(expr1), sympify(expr2))

    _expr1 = property(lambda self: self.args[0])
    _expr2 = property(lambda self: self.args[1])


class Dot(Expr):
    """An unevaluated dot product: ``Dot(v1, v2).doit()`` is
    ``dot(v1, v2)``."""

    __slots__ = ()

    def __new__(cls, expr1, expr2):
        return _r._vec_new("Dot", sympify(expr1), sympify(expr2))

    _expr1 = property(lambda self: self.args[0])
    _expr2 = property(lambda self: self.args[1])


_r._register_more(
    {c.__name__: c for c in (BaseVector, VectorAdd, VectorMul, VectorZero, Cross, Dot)}
)
Vector.zero = VectorZero()
Vector._add_func = VectorAdd

_r._native_install(Cross, "Cross")

_r._native_install(Dot, "Dot")

_r._native_install(Vector, "Vector")

import sys as _sys

cross = _r._native_function("vector.cross", _sys.modules[__name__])
dot = _r._native_function("vector.dot", _sys.modules[__name__])
