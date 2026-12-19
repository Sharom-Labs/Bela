"""Rigid-body state and native mechanics operations."""

from abc import update_abstractmethods as _update_abstractmethods

from sympy_bela import _sympy_bela as _r
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

from .body_base import BodyBase

__all__ = ["RigidBody"]

# Preserve the default warning helper identity across live module overrides.
_native_energy_warning45 = sympy_deprecation_warning
_rigid_set = _r._native_function("_slim_ph5_rigid_set")


class RigidBody(BodyBase):
    @property
    def frame(self):
        return self._frame

    @frame.setter
    def frame(self, F):
        _rigid_set(self, F, "frame")

    @property
    def x(self):
        return self.frame.x

    @property
    def y(self):
        return self.frame.y

    @property
    def z(self):
        return self.frame.z

    @property
    def inertia(self):
        return self._inertia

    @inertia.setter
    def inertia(self, I):
        _rigid_set(self, I, "inertia")

    @property
    def central_inertia(self):
        return self._central_inertia

    @central_inertia.setter
    def central_inertia(self, I):
        _rigid_set(self, I, "central_inertia")


_r._native_install(RigidBody, "RigidBody")
_update_abstractmethods(RigidBody)
