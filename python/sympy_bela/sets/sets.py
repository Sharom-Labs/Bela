"""The part of SymPy's ``sympy.sets.sets`` that bela has (defined in
``sympy_bela.sets``), and ``SetKind``."""

from sympy_bela.core import S
from sympy_bela.kind import Kind
from sympy_bela.sets import (
    Complement,
    DisjointUnion,
    FiniteSet,
    Intersection,
    Interval,
    ProductSet,
    Set,
    SymmetricDifference,
    Union,
    imageset,
)

__all__ = [
    "Complement",
    "DisjointUnion",
    "EmptySet",
    "FiniteSet",
    "Intersection",
    "Interval",
    "ProductSet",
    "Set",
    "SetKind",
    "SymmetricDifference",
    "Union",
    "UniversalSet",
    "imageset",
]

# The classes of the singletons (``sympy.sets`` binds the instances).
EmptySet = type(S.EmptySet)
UniversalSet = type(S.UniversalSet)


class SetKind(Kind):
    """The kind of sets, with the kind of their elements (none for the
    empty set's ``SetKind()``)."""

    def __new__(cls, element_kind=None):
        obj = super().__new__(cls, element_kind)
        obj.element_kind = element_kind
        return obj

    def __repr__(self):
        if not self.element_kind:
            return "SetKind()"
        return f"SetKind({self.element_kind})"


import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

set_add = _r4n._native_function("set_add", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

set_div = _r4n._native_function("set_div", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

set_mul = _r4n._native_function("set_mul", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

set_pow = _r4n._native_function("set_pow", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

set_sub = _r4n._native_function("set_sub", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

simplify_intersection = _r4n._native_function(
    "simplify_intersection", _r4sys.modules[__name__]
)

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

simplify_union = _r4n._native_function("simplify_union", _r4sys.modules[__name__])

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(Complement, "Complement")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(FiniteSet, "FiniteSet")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(ProductSet, "ProductSet")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(SymmetricDifference, "SymmetricDifference")

is_function_invertible_in_set = _r4n._native_function(
    "is_function_invertible_in_set", __import__("sys").modules[__name__]
)
