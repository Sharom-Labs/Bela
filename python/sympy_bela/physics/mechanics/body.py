"""Deprecated hybrid mechanics Body; native behavior with source class hierarchy."""

from sympy_bela import _sympy_bela as _r

from .particle import Particle
from .rigidbody import RigidBody

__all__ = ["Body"]

_body_init = _r._native_function("_slim_ph5_legacy_init")
_body_inertia = _r._native_function("_slim_ph5_legacy_inertia")
_body_rigid = _r._native_function("_slim_ph5_legacy_rigid")


class Body(RigidBody, Particle):
    def __init__(
        self, name, masscenter=None, mass=None, frame=None, central_inertia=None
    ):
        _body_init(self, name, masscenter, mass, frame, central_inertia)

    @property
    def loads(self):
        return self._loads

    @property
    def inertia(self):
        return _body_inertia(self)

    @inertia.setter
    def inertia(self, I):
        RigidBody.inertia.fset(self, I)

    @property
    def is_rigidbody(self):
        return _body_rigid(self)


_r._native_install(Body, "Body")
