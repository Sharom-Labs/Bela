"""SymPy's ``sympy.geometry.ellipse``: ``Ellipse`` and ``Circle``, shells
over ``bela_geometry::ellipse``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Dummy

from .entity import GeometrySet
from .exceptions import GeometryError  # noqa: F401

__all__ = ["Circle", "Ellipse"]

_g = _r._geom

x, y = [Dummy("ellipse_dummy", real=True) for i in range(2)]


class Ellipse(GeometrySet):
    """An elliptical GeometryEntity."""

    __slots__ = ()

    def __new__(cls, center=None, hradius=None, vradius=None, eccentricity=None, **kwargs):  # fmt: skip
        return _r._geom_new("Ellipse", center, hradius, vradius, eccentricity)

    @property
    def ambient_dimension(self):
        return 2

    @property
    def apoapsis(self):
        return _g("apoapsis", self)

    @property
    def area(self):
        return _g("area", self)

    @property
    def bounds(self):
        return _g("bounds", self)

    @property
    def center(self):
        return self.args[0]

    @property
    def circumference(self):
        return _g("circumference", self)

    @property
    def eccentricity(self):
        return _g("eccentricity", self)

    @property
    def foci(self):
        return _g("foci", self)

    @property
    def focus_distance(self):
        return _g("focus_distance", self)

    @property
    def hradius(self):
        return _g("hradius", self)

    @property
    def major(self):
        return _g("major", self)

    @property
    def minor(self):
        return _g("minor", self)

    @property
    def periapsis(self):
        return _g("periapsis", self)

    @property
    def semilatus_rectum(self):
        return _g("semilatus_rectum", self)

    @property
    def vradius(self):
        return _g("vradius", self)


class Circle(Ellipse):
    """A circle in space."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _r._geom_new("Circle", *args, **kwargs)

    @property
    def circumference(self):
        return _g("circumference", self)

    @property
    def radius(self):
        return self.args[1]

    @property
    def vradius(self):
        return _g("vradius", self)


_r._register_more({"Ellipse": Ellipse, "Circle": Circle})


# Shared descriptors replace the public method shells.
_r._native_install(Ellipse, "Ellipse")

_r._native_install(Circle, "Circle")
