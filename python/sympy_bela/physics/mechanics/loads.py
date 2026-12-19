"""Load class shells with native validation and tuple operations."""

import sys as _sys
from abc import ABC
from collections import namedtuple

from sympy_bela import _sympy_bela as _r

__all__ = ["Force", "LoadBase", "Torque"]


class LoadBase(ABC, namedtuple("LoadBase", ["location", "vector"])):
    """Abstract base class for the various loading types."""


# `__add__`/`__mul__` are shared-table methods (namedtuple layout, A7.3c);
# the source's aliases are the same function objects.
_r._native_install(LoadBase, "LoadBase")
LoadBase.__radd__ = LoadBase.__add__
LoadBase.__rmul__ = LoadBase.__mul__


class Force(LoadBase):
    @property
    def point(self):
        return self.location

    @property
    def force(self):
        return self.vector


class Torque(LoadBase):
    @property
    def frame(self):
        return self.location

    @property
    def torque(self):
        return self.vector


_r._native_install(Force, "Force")
_r._native_install(Torque, "Torque")
gravity = _r._native_function("gravity", _sys.modules[__name__])
_parse_load = _r._native_function("_slim_ph5_parse_load", _sys.modules[__name__])
