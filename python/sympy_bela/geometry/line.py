"""SymPy's ``sympy.geometry.line``: lines, rays and segments in 2-D, 3-D
and n-D, shells over ``bela_geometry::linear``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Dummy
from sympy_bela.utilities.misc import Undecidable  # noqa: F401

from .entity import GeometrySet
from .exceptions import GeometryError  # noqa: F401

__all__ = [
    "Line",
    "Line2D",
    "Line3D",
    "LinearEntity",
    "LinearEntity2D",
    "LinearEntity3D",
    "Ray",
    "Ray2D",
    "Ray3D",
    "Segment",
    "Segment2D",
    "Segment3D",
]

_g = _r._geom

t, u = [Dummy("line_dummy") for i in range(2)]


class LinearEntity(GeometrySet):
    """A base class for all linear entities (Line, Ray and Segment) in
    n-dimensional Euclidean space."""

    __slots__ = ()

    def __new__(cls, p1, p2=None, **kwargs):
        return _r._geom_new("LinearEntity", p1, p2, **kwargs)

    def _span_test(self, other):
        return _g("_span_test", self, other)

    @property
    def ambient_dimension(self):
        return len(self.p1)

    @property
    def direction(self):
        return _g("direction", self)

    @property
    def length(self):
        return _g("length", self)

    @property
    def p1(self):
        return self.args[0]

    @property
    def p2(self):
        return self.args[1]

    @property
    def points(self):
        return (self.p1, self.p2)


class Line(LinearEntity):
    """An infinite line in space."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _r._geom_new("Line", *args, **kwargs)


class Ray(LinearEntity):
    """A Ray is a semi-line in the space with a source point and a
    direction."""

    __slots__ = ()

    def __new__(cls, p1, p2=None, **kwargs):
        return _r._geom_new("Ray", p1, p2, **kwargs)

    @property
    def source(self):
        return self.p1


class Segment(LinearEntity):
    """A line segment in space."""

    __slots__ = ()

    def __new__(cls, p1, p2, **kwargs):
        return _r._geom_new("Segment", p1, p2, **kwargs)

    @property
    def length(self):
        return _g("length", self)

    @property
    def midpoint(self):
        return _g("midpoint", self)


class LinearEntity2D(LinearEntity):
    """A base class for all linear entities (line, ray and segment) in a
    2-dimensional Euclidean space."""

    __slots__ = ()

    def __new__(cls, p1, p2=None, **kwargs):
        return _r._geom_new("LinearEntity2D", p1, p2, **kwargs)

    @property
    def bounds(self):
        return _g("bounds", self)

    @property
    def slope(self):
        return _g("slope", self)


class Line2D(LinearEntity2D, Line):
    """An infinite line in 2D space."""

    __slots__ = ()

    def __new__(cls, p1, pt=None, slope=None, **kwargs):
        return _r._geom_new("Line2D", p1, pt, slope)

    @property
    def coefficients(self):
        return _g("coefficients", self)


class Ray2D(LinearEntity2D, Ray):
    """A Ray is a semi-line in the space with a source point and a
    direction."""

    __slots__ = ()

    def __new__(cls, p1, pt=None, angle=None, **kwargs):
        return _r._geom_new("Ray2D", p1, pt, angle)

    @property
    def xdirection(self):
        return _g("xdirection", self)

    @property
    def ydirection(self):
        return _g("ydirection", self)


class Segment2D(LinearEntity2D, Segment):
    """A line segment in 2D space."""

    __slots__ = ()

    def __new__(cls, p1, p2, **kwargs):
        return _r._geom_new("Segment2D", p1, p2)


class LinearEntity3D(LinearEntity):
    """An base class for all linear entities (line, ray and segment) in a
    3-dimensional Euclidean space."""

    __slots__ = ()
    ambient_dimension = 3

    def __new__(cls, p1, p2, **kwargs):
        return _r._geom_new("LinearEntity3D", p1, p2, **kwargs)

    @property
    def direction_ratio(self):
        return _g("direction_ratio", self)

    @property
    def direction_cosine(self):
        return _g("direction_cosine", self)


class Line3D(LinearEntity3D, Line):
    """An infinite 3D line in space."""

    __slots__ = ()

    def __new__(cls, p1, pt=None, direction_ratio=(), **kwargs):
        return _r._geom_new("Line3D", p1, pt, direction_ratio)


class Ray3D(LinearEntity3D, Ray):
    """A Ray is a semi-line in the space with a source point and a
    direction."""

    __slots__ = ()

    def __new__(cls, p1, pt=None, direction_ratio=(), **kwargs):
        return _r._geom_new("Ray3D", p1, pt, direction_ratio)

    @property
    def xdirection(self):
        return _g("xdirection", self)

    @property
    def ydirection(self):
        return _g("ydirection", self)

    @property
    def zdirection(self):
        return _g("zdirection", self)


class Segment3D(LinearEntity3D, Segment):
    """A line segment in a 3D space."""

    __slots__ = ()

    def __new__(cls, p1, p2, **kwargs):
        return _r._geom_new("Segment3D", p1, p2)


_r._register_more(
    {
        c.__name__: c
        for c in (
            LinearEntity,
            LinearEntity2D,
            LinearEntity3D,
            Line,
            Ray,
            Segment,
            Line2D,
            Ray2D,
            Segment2D,
            Line3D,
            Ray3D,
            Segment3D,
        )
    }
)


# Shared descriptors replace the public method shells.
_r._native_install(LinearEntity, "LinearEntity")
_r._native_install(Line, "Line")
_r._native_install(Ray, "Ray")
_r._native_install(Segment, "Segment")
_r._native_install(LinearEntity2D, "LinearEntity2D")
_r._native_install(Line2D, "Line2D")
_r._native_install(Ray2D, "Ray2D")
_r._native_install(Line3D, "Line3D")
