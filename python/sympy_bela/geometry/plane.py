"""SymPy's ``sympy.geometry.plane``: ``Plane``, a shell over
``bela_geometry::plane``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.symbol import Dummy
from sympy_bela.utilities.misc import Undecidable  # noqa: F401

from .entity import GeometryEntity

__all__ = ["Plane"]

_g = _r._geom

x, y, z, t = [Dummy("plane_dummy") for i in range(4)]


class Plane(GeometryEntity):
    """A plane: a flat, two-dimensional surface in 3-D space."""

    __slots__ = ()

    def __new__(cls, p1, a=None, b=None, **kwargs):
        return _r._geom_new("Plane", p1, a, b, **kwargs)

    def __contains__(self, o):
        return _g("__contains__", self, o)

    @property
    def normal_vector(self):
        return self.args[1]

    @property
    def p1(self):
        return self.args[0]

    @property
    def ambient_dimension(self):
        return self.p1.ambient_dimension


_r._register_more({"Plane": Plane})

_r._native_install(Plane, "Plane")
