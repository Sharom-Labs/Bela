"""Native inertia dyadics and tuple-compatible inertia records."""

import sys as _sys
from collections import namedtuple

from sympy_bela import _sympy_bela as _r

__all__ = ["Inertia", "inertia", "inertia_of_point_mass"]


class Inertia(namedtuple("Inertia", ["dyadic", "point"])):
    __slots__ = ()

    def __add__(self, other):
        pass  # Replaced by the shared method descriptor below.

    def __mul__(self, other):
        pass  # Replaced by the shared method descriptor below.

    __radd__ = __add__
    __rmul__ = __mul__


_r._native_install(Inertia, "Inertia")
Inertia.__radd__ = Inertia.__add__
Inertia.__rmul__ = Inertia.__mul__
inertia = _r._native_function("inertia", _sys.modules[__name__])
inertia_of_point_mass = _r._native_function(
    "inertia_of_point_mass", _sys.modules[__name__]
)
