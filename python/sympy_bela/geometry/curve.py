"""SymPy's ``sympy.geometry.curve``: ``Curve``, a shell over
``bela_geometry::curve``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

from .entity import GeometrySet

__all__ = ["Curve"]

_g = _r._geom


class Curve(GeometrySet):
    """A curve in space, given by functions of a parameter."""

    __slots__ = ()

    def __new__(cls, function, limits):
        return _r._geom_new("Curve", function, limits)

    def __call__(self, f):
        return self.subs(self.parameter, f)

    @property
    def free_symbols(self):
        return _g("free_symbols", self)

    @property
    def ambient_dimension(self):
        return len(self.args[0])

    @property
    def functions(self):
        return self.args[0]

    @property
    def limits(self):
        return self.args[1]

    @property
    def parameter(self):
        return self.args[1][0]

    @property
    def length(self):
        return _g("length", self)


_r._register_more({"Curve": Curve})

_r._native_install(Curve, "Curve")
