"""Ideals with ordinary instance state and shared-table method bodies."""

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela._sympy_bela.polys import agca as _backend
from sympy_bela.polys.polyerrors import CoercionFailed  # noqa: F401 - live binding
from sympy_bela.polys.polyutils import IntegerPowerable

__all__ = ["Ideal", "ModuleImplementedIdeal"]


class Ideal(IntegerPowerable):
    """Abstract base class for ideals."""


class ModuleImplementedIdeal(Ideal):
    """Ideal implementation relying on the modules code."""

    @property
    def gens(self):
        return _runtime.obj_property(
            self, "sympy.polys.agca.ideals.ModuleImplementedIdeal", "gens"
        )


_r._native_install(Ideal, "Ideal")
_r._native_install(ModuleImplementedIdeal, "ModuleImplementedIdeal")
_backend.Ideal = Ideal
_backend.ModuleImplementedIdeal = ModuleImplementedIdeal
