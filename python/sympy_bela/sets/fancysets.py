"""``sympy.sets.fancysets``'s sets built on other sets: ``ImageSet`` and the
complex regions (``ComplexRegion``, ``CartesianComplexRegion``,
``PolarComplexRegion``, ``S.Complexes``), with ``normalize_theta_set``.

The classes are shells over ``bela_sets::fancysets``.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

_sv1_imageset_op = _r._native_function("slim_sv1_imageset_op")
_sv1_complex_region_op = _r._native_function("slim_sv1_complex_region_op")
from sympy_bela.core import S
from sympy_bela.core.singleton import _SINGLETON_CLASSES
from sympy_bela.core.sympify import _sympify
from sympy_bela.sets import (
    FiniteSet,
    Integers,
    Naturals,
    Naturals0,
    ProductSet,
    Range,
    Rationals,
    Reals,
    Set,
)

__all__ = [
    "CartesianComplexRegion",
    "ComplexRegion",
    "Complexes",
    "ImageSet",
    "Integers",
    "Naturals",
    "Naturals0",
    "PolarComplexRegion",
    "Range",
    "Rationals",
    "Reals",
    "normalize_theta_set",
]


def _as_set(s):
    if isinstance(s, (set, frozenset)):
        return FiniteSet(*s)
    return _sympify(s)


class ImageSet(Set):
    """``ImageSet(lamda, *base_sets)``: the image of the base sets under a
    ``Lambda``."""

    __slots__ = ()

    def __new__(cls, flambda, *sets):
        return _r._set_new("ImageSet", [flambda, *(_as_set(s) for s in sets)])

    lamda = property(lambda self: self.args[0])
    base_sets = property(lambda self: self.args[1:])

    @property
    def base_set(self):
        return _sv1_imageset_op("base_set", self)

    @property
    def base_pset(self):
        return ProductSet(*self.base_sets)

    def __iter__(self):
        seen = set()
        for i in self.base_pset:
            val = self.lamda(*i)
            if val in seen:
                continue
            seen.add(val)
            yield val

    def _is_multivariate(self):
        return len(self.lamda.variables) > 1

    @property
    def is_iterable(self):
        return all(s.is_iterable for s in self.base_sets)


class ComplexRegion(Set):
    """``ComplexRegion(sets, polar=False)``: a region of the complex plane,
    from the product sets of the real and imaginary parts (or of the
    modulus and the angle)."""

    __slots__ = ()
    is_ComplexRegion = True

    def __new__(cls, sets, polar=False):
        if polar is False:
            return CartesianComplexRegion(sets)
        if polar is True:
            return PolarComplexRegion(sets)
        raise ValueError("polar should be either True or False")

    @property
    def sets(self):
        return _sv1_complex_region_op("sets", self)

    @property
    def psets(self):
        return tuple(_r._complex_region_list("psets", self))

    @property
    def a_interval(self):
        return _sv1_complex_region_op("a_interval", self)

    @property
    def b_interval(self):
        return _sv1_complex_region_op("b_interval", self)

    @property
    def _measure(self):
        return self.measure

    @property
    def variables(self):
        return tuple(_r._complex_region_list("variables", self))

    @property
    def expr(self):
        return _sv1_complex_region_op("expr", self)


class CartesianComplexRegion(ComplexRegion):
    """``x + I*y`` for ``(x, y)`` in ``sets``."""

    __slots__ = ()
    polar = False

    def __new__(cls, sets):
        return _r._complex_region(_sympify(sets), False)


class PolarComplexRegion(ComplexRegion):
    """``r*(cos(theta) + I*sin(theta))`` for ``(r, theta)`` in ``sets``."""

    __slots__ = ()
    polar = True

    def __new__(cls, sets):
        return _r._complex_region(_sympify(sets), True)


class Complexes(CartesianComplexRegion):
    """The complex numbers, ``S.Complexes``."""

    __slots__ = ()
    is_empty = False
    is_finite_set = False

    def __new__(cls):
        return _r._set_singleton("Complexes")

    def __reduce__(self):
        return (type(self), ())

    @property
    def kind(self):
        # SymPy's ``ComplexRegion._kind`` reads ``args[0]``, which
        # ``S.Complexes`` doesn't have.
        raise IndexError("tuple index out of range")

    @property
    def sets(self):
        return ProductSet(S.Reals, S.Reals)

    @property
    def psets(self):
        return (self.sets,)


_r._register_more(
    {
        c.__name__: c
        for c in (ImageSet, CartesianComplexRegion, PolarComplexRegion, Complexes)
    }
)
_SINGLETON_CLASSES["Complexes"] = Complexes

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

normalize_theta_set = _r4n._native_function(
    "normalize_theta_set", _r4sys.modules[__name__]
)

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(ComplexRegion, "ComplexRegion")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(ImageSet, "ImageSet")
