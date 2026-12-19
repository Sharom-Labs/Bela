"""SymPy's ``sympy.geometry.parabola``: ``Parabola``, a shell over
``bela_geometry::parabola``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.singleton import S

from .entity import GeometrySet

__all__ = ["Parabola"]

_g = _r._geom


class Parabola(GeometrySet):
    """A parabola: the points equidistant from a focus and a directrix."""

    __slots__ = ()

    def __new__(cls, focus=None, directrix=None, **kwargs):
        return _r._geom_new("Parabola", focus, directrix)

    @property
    def ambient_dimension(self):
        return 2

    @property
    def axis_of_symmetry(self):
        return _g("axis_of_symmetry", self)

    @property
    def directrix(self):
        return self.args[1]

    @property
    def eccentricity(self):
        return S.One

    @property
    def focal_length(self):
        return _g("focal_length", self)

    @property
    def focus(self):
        return self.args[0]

    @property
    def p_parameter(self):
        return _g("p_parameter", self)

    @property
    def vertex(self):
        return _g("vertex", self)


_r._register_more({"Parabola": Parabola})

_r._native_install(Parabola, "Parabola")
