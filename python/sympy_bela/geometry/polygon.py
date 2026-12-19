"""SymPy's ``sympy.geometry.polygon``: ``Polygon``, ``RegularPolygon`` and
``Triangle``, shells over ``bela_geometry::polygon``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Dummy

from .entity import GeometrySet
from .exceptions import GeometryError  # noqa: F401

__all__ = ["Polygon", "RegularPolygon", "Triangle", "deg", "rad"]

_g = _r._geom

x, y, T = [Dummy("polygon_dummy", real=True) for i in range(3)]


def _me(p):
    """The polygon ``p`` is now: a ``RegularPolygon`` after ``spin``."""
    return getattr(p, "_spun", p)


def _g_me(name, p, *args, **kwargs):
    return _g(name, _me(p), *args, **kwargs)


class Polygon(GeometrySet):
    """A two-dimensional polygon."""

    __slots__ = ()

    def __new__(cls, *args, n=0, **kwargs):
        return _r._geom_new("Polygon", *args, n=n, **kwargs)

    def __eq__(self, o):
        return _g("__eq__", self, o)

    def __hash__(self):
        return hash((type(self).__name__, self._hashable_content()))

    def _hashable_content(self):
        return _g("_hashable_content", self)

    @property
    def area(self):
        return _g("area", self)

    @staticmethod
    def _is_clockwise(a, b, c):
        return _g("Polygon._is_clockwise", None, a, b, c)

    @property
    def angles(self):
        return _g("angles", self)

    @property
    def ambient_dimension(self):
        return self.vertices[0].ambient_dimension

    @property
    def perimeter(self):
        return _g("perimeter", self)

    @property
    def vertices(self):
        return _g("vertices", self)

    @property
    def centroid(self):
        return _g("centroid", self)

    @property
    def sides(self):
        return _g("sides", self)

    @property
    def bounds(self):
        return _g("bounds", self)

    def _do_poly_distance(self, e2):
        return _g("_do_poly_distance", self, e2)

    def __contains__(self, o):
        return _g("__contains__", self, o)


class RegularPolygon(Polygon):
    """A regular polygon."""

    # Not slotted: ``spin`` rotates the polygon in place, as in SymPy,
    # keeping the rotated polygon in ``_spun``.

    def __new__(cls, c, r, n, rot=0, **kwargs):
        return _r._geom_new("RegularPolygon", c, r, n, rot, **kwargs)

    @property
    def args(self):
        return _r.Base.args.__get__(_me(self))

    _center = property(lambda self: self.args[0])
    _radius = property(lambda self: self.args[1])
    _n = property(lambda self: self.args[2])
    _rot = property(lambda self: self.args[3])

    @property
    def free_symbols(self):
        return set(_r.free_symbols(_me(self)))

    def __str__(self):
        return "RegularPolygon({}, {}, {}, {})".format(*self.args)

    def __repr__(self):
        return "RegularPolygon({}, {}, {}, {})".format(*self.args)

    @property
    def area(self):
        return _g_me("area", self)

    @property
    def length(self):
        return _g_me("length", self)

    @property
    def center(self):
        return self.args[0]

    centroid = center

    @property
    def circumcenter(self):
        return self.center

    @property
    def radius(self):
        return self.args[1]

    @property
    def circumradius(self):
        return self.radius

    @property
    def rotation(self):
        return self.args[3]

    @property
    def apothem(self):
        return _g_me("apothem", self)

    @property
    def inradius(self):
        return self.apothem

    @property
    def interior_angle(self):
        return _g_me("interior_angle", self)

    @property
    def exterior_angle(self):
        return _g_me("exterior_angle", self)

    @property
    def circumcircle(self):
        return _g_me("circumcircle", self)

    @property
    def incircle(self):
        return _g_me("incircle", self)

    @property
    def angles(self):
        return _g_me("angles", self)

    @property
    def vertices(self):
        return _g_me("vertices", self)

    def __eq__(self, o):
        return _g_me("__eq__", self, _me(o) if isinstance(o, RegularPolygon) else o)

    def __hash__(self):
        return Polygon.__hash__(_me(self))


class Triangle(Polygon):
    """A polygon with three vertices and three sides."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _r._geom_new("Triangle", *args, **kwargs)

    @property
    def vertices(self):
        return self.args

    @property
    def altitudes(self):
        return _g("altitudes", self)

    @property
    def orthocenter(self):
        return _g("orthocenter", self)

    @property
    def circumcenter(self):
        return _g("circumcenter", self)

    @property
    def circumradius(self):
        return _g("circumradius", self)

    @property
    def circumcircle(self):
        return _g("circumcircle", self)

    @property
    def incenter(self):
        return _g("incenter", self)

    @property
    def inradius(self):
        return _g("inradius", self)

    @property
    def incircle(self):
        return _g("incircle", self)

    @property
    def exradii(self):
        return _g("exradii", self)

    @property
    def excenters(self):
        return _g("excenters", self)

    @property
    def medians(self):
        return _g("medians", self)

    @property
    def medial(self):
        return _g("medial", self)

    @property
    def nine_point_circle(self):
        return _g("nine_point_circle", self)

    @property
    def eulerline(self):
        return _g("eulerline", self)


def _asa(d1, l, d2):
    """Return triangle having side with length l on the x-axis."""
    return _g("_asa", None, d1, l, d2)


def _sss(l1, l2, l3):
    """Return triangle having side of length l1 on the x-axis."""
    return _g("_sss", None, l1, l2, l3)


def _sas(l1, d, l2):
    """Return triangle having side with length l2 on the x-axis."""
    return _g("_sas", None, l1, d, l2)


_r._register_more(
    {"Polygon": Polygon, "RegularPolygon": RegularPolygon, "Triangle": Triangle}
)

_r._native_install(Polygon, "Polygon")

_r._native_install(Triangle, "Triangle")

import sys as _sys

rad = _r._native_function("geometry.rad", _sys.modules[__name__])
deg = _r._native_function("geometry.deg", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(RegularPolygon, "RegularPolygon")
