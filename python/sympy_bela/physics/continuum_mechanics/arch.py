"""Parabolic three-hinged arches, as ``sympy.physics.continuum_mechanics.arch``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import Min, Symbol, cos, diff, limit, rad, sin, sqrt, sympify  # noqa: F401 - live source globals

_arch_init = _r._native_function("_slim_ph3_arch_init", _sys.modules[__name__])
_arch_shape = _r._native_function("_slim_ph3_arch_shape", _sys.modules[__name__])
_arch_draw = _r._native_function("_slim_ph3_arch_draw", _sys.modules[__name__])

__all__ = ["Arch"]


class Arch:
    def __init__(self, left_support, right_support, **kwargs):
        _arch_init(self, left_support, right_support, kwargs)

    @property
    def get_shape_eqn(self):
        "returns the equation of the shape of arch developed"
        return _arch_shape(self)

    get_loads = property(lambda self: self._loads)
    supports = property(lambda self: self._supports)
    left_support = property(lambda self: self._left_support)
    right_support = property(lambda self: self._right_support)
    reaction_force = property(lambda self: self._reaction_force)

    def draw(self):
        return _arch_draw(self)


_r._native_install(Arch, "Arch")
