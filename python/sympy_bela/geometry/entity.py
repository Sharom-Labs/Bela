"""SymPy's ``sympy.geometry.entity``: ``GeometryEntity`` and
``GeometrySet``, shells over ``bela_geometry`` (``_r._geom``), and
the transformation matrices ``translate``, ``scale`` and ``rotate``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.core.symbol import Dummy
from sympy_bela.sets import Set

__all__ = ["GeometryEntity", "GeometrySet", "rotate", "scale", "translate"]

_g = _r._geom

# How entities are ordered; used by __cmp__ in GeometryEntity
ordering_of_classes = [
    "Point2D",
    "Point3D",
    "Point",
    "Segment2D",
    "Ray2D",
    "Line2D",
    "Segment3D",
    "Line3D",
    "Ray3D",
    "Segment",
    "Ray",
    "Line",
    "Plane",
    "Triangle",
    "RegularPolygon",
    "Polygon",
    "Circle",
    "Ellipse",
    "Curve",
    "Parabola",
]

x, y = [Dummy("entity_dummy") for i in range(2)]
T = Dummy("entity_dummy", real=True)


class GeometryEntity(Basic, EvalfMixin):
    """The base class for all geometrical entities."""

    __slots__: tuple[str, ...] = ()

    def __new__(cls, *args, **kwargs):
        return _r._geom_new(cls.__name__, *args, **kwargs)

    def __cmp__(self, other):
        return _g("__cmp__", self, other)

    def __contains__(self, other):
        return _g("__contains__", self, other)

    def __getnewargs__(self):
        return tuple(self.args)

    def __ne__(self, o):
        return not self == o

    def __radd__(self, a):
        return a.__add__(self)

    def __rtruediv__(self, a):
        return a.__truediv__(self)

    def __rmul__(self, a):
        return a.__mul__(self)

    def __rsub__(self, a):
        return a.__sub__(self)

    def __reduce__(self):
        return (_r._geom_new, (type(self).__name__, *self.__getnewargs__()))

    def _repr_svg_(self):
        return _g("_repr_svg_", self)

    def _svg(self, scale_factor=1.0, fill_color="#66cc99"):
        return _g("_svg", self, scale_factor, fill_color)

    @property
    def ambient_dimension(self):
        return _g("ambient_dimension", self)

    @property
    def bounds(self):
        return _g("bounds", self)

    def intersection(self, o):
        return _g("intersection", self, o)

    def is_similar(self, other):
        return _g("is_similar", self, other)

    def evalf(self, n=15, subs=None, maxn=100, chop=False, strict=False, quad=None, verbose=False):  # fmt: skip
        return _g("evalf", self, n)

    n = evalf


class GeometrySet(GeometryEntity, Set):
    """Parent class of all GeometryEntity that are also Sets (compatible
    with sympy.sets)."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _r._geom_new(cls.__name__, *args, **kwargs)

    __contains__ = GeometryEntity.__contains__
    __eq__ = Basic.__eq__
    __hash__ = Basic.__hash__
    evalf = GeometryEntity.evalf
    n = GeometryEntity.evalf

    def _contains(self, other):
        return _g("_contains", self, other)


_r._register_more({"GeometryEntity": GeometryEntity})


_r._native_install(GeometryEntity, "GeometryEntity")

import sys as _sys

translate = _r._native_function("geometry.translate", _sys.modules[__name__])
rotate = _r._native_function("geometry.rotate", _sys.modules[__name__])
scale = _r._native_function("geometry.scale", _sys.modules[__name__])
