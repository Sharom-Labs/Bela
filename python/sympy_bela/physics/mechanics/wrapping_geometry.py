"""Wrapping geometry shells with native geodesic algorithms."""

import sys as _sys
from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.vector import Vector, dot  # noqa: F401 - live source bindings
from sympy_bela.sympy import (
    Eq,  # noqa: F401 - live source binding
    Integer,  # noqa: F401 - live source binding
    _runtime,
    acos,  # noqa: F401 - live source binding
    atan2,  # noqa: F401 - live source binding
    cancel,  # noqa: F401 - live source binding
    pi,  # noqa: F401 - live source binding
    sqrt,  # noqa: F401 - live source binding
    sympify,  # noqa: F401 - live source binding
    tan,  # noqa: F401 - live source binding
    trigsimp,  # noqa: F401 - live source binding
)

__all__ = ["WrappingCylinder", "WrappingGeometryBase", "WrappingSphere"]

_wrap_set = _r._native_function("_slim_ph5_wrap_set")


class WrappingGeometryBase(ABC):
    """Abstract base class for all geometry classes to inherit from."""

    @property
    @abstractmethod
    def point(cls):
        return _runtime.obj_property(
            cls,
            "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase",
            "point",
        )


_r._native_install(WrappingGeometryBase, "WrappingGeometryBase")
for _abstract in ("point_on_surface", "geodesic_length", "geodesic_end_vectors"):
    abstractmethod(getattr(WrappingGeometryBase, _abstract))
update_abstractmethods(WrappingGeometryBase)
del _abstract


class WrappingSphere(WrappingGeometryBase):
    @property
    def radius(self):
        return self._radius

    @radius.setter
    def radius(self, radius):
        _wrap_set(self, radius, "radius")

    @property
    def point(self):
        return self._point

    @point.setter
    def point(self, point):
        _wrap_set(self, point, "point")


_r._native_install(WrappingSphere, "WrappingSphere")
update_abstractmethods(WrappingSphere)


class WrappingCylinder(WrappingGeometryBase):
    @property
    def radius(self):
        return self._radius

    @radius.setter
    def radius(self, radius):
        _wrap_set(self, radius, "radius")

    @property
    def point(self):
        return self._point

    @point.setter
    def point(self, point):
        _wrap_set(self, point, "point")

    @property
    def axis(self):
        return self._axis

    @axis.setter
    def axis(self, axis):
        _wrap_set(self, axis, "axis")


_r._native_install(WrappingCylinder, "WrappingCylinder")
update_abstractmethods(WrappingCylinder)

_directional_atan = _r._native_function("_directional_atan", _sys.modules[__name__])
