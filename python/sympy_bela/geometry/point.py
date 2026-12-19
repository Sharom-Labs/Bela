"""SymPy's ``sympy.geometry.point``: ``Point``, ``Point2D`` and
``Point3D``, shells over ``bela_geometry::point``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.utilities.misc import Undecidable  # noqa: F401

from .entity import GeometryEntity
from .exceptions import GeometryError  # noqa: F401

__all__ = ["Point", "Point2D", "Point3D"]

_g = _r._geom


class Point(GeometryEntity):
    """A point in a n-dimensional Euclidean space."""

    __slots__ = ()
    is_Point = True

    def __new__(cls, *args, **kwargs):
        return _r._geom_new("Point", *args, **kwargs)

    def __abs__(self):
        return _g("__abs__", self)

    def __add__(self, other):
        return _g("__add__", self, other)

    def __contains__(self, item):
        return item in self.args

    def __truediv__(self, divisor):
        return _g("__truediv__", self, divisor)

    def __getitem__(self, key):
        return self.args[key]

    def __iter__(self):
        return self.args.__iter__()

    def __len__(self):
        return len(self.args)

    def __mul__(self, factor):
        return _g("__mul__", self, factor)

    def __rmul__(self, factor):
        return self.__mul__(factor)

    def __neg__(self):
        return _g("__neg__", self)

    def __sub__(self, other):
        return _g("__sub__", self, other)

    @classmethod
    def _normalize_dimension(cls, *points, **kwargs):
        return _g("Point._normalize_dimension", cls.__name__, *points, **kwargs)

    @property
    def ambient_dimension(self):
        return getattr(self, "_ambient_dimension", len(self))

    @property
    def is_nonzero(self):
        return _g("is_nonzero", self)

    @property
    def is_zero(self):
        return _g("is_zero", self)

    @property
    def length(self):
        return _g("length", self)

    @property
    def origin(self):
        return _g("origin", self)

    @property
    def orthogonal_direction(self):
        return _g("orthogonal_direction", self)

    @property
    def unit(self):
        return _g("unit", self)


class Point2D(Point):
    """A point in a 2-dimensional Euclidean space."""

    __slots__ = ()
    _ambient_dimension = 2

    def __new__(cls, *args, _nocheck=False, **kwargs):
        return _r._geom_new("Point2D", *args, **kwargs)

    def __contains__(self, item):
        return item == self

    @property
    def bounds(self):
        return _g("bounds", self)

    @property
    def coordinates(self):
        return self.args

    @property
    def x(self):
        return self.args[0]

    @property
    def y(self):
        return self.args[1]


class Point3D(Point):
    """A point in a 3-dimensional Euclidean space."""

    __slots__ = ()
    _ambient_dimension = 3

    def __new__(cls, *args, _nocheck=False, **kwargs):
        return _r._geom_new("Point3D", *args, **kwargs)

    def __contains__(self, item):
        return item == self

    @property
    def coordinates(self):
        return self.args

    @property
    def x(self):
        return self.args[0]

    @property
    def y(self):
        return self.args[1]

    @property
    def z(self):
        return self.args[2]


_r._register_more({"geometry.Point": Point, "Point2D": Point2D, "Point3D": Point3D})


# Shared descriptors replace the public method shells.
_r._native_install(Point, "Point")
_r._native_install(Point2D, "Point2D")
_r._native_install(Point3D, "Point3D")
