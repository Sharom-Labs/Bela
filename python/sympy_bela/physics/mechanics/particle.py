"""Particle class shell backed by native mechanics algorithms."""

from abc import update_abstractmethods as _update_abstractmethods

from sympy_bela import _sympy_bela as _r
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

from .body_base import BodyBase

__all__ = ["Particle"]

# Preserve the default warning helper identity across live module overrides.
_native_energy_warning45 = sympy_deprecation_warning


class Particle(BodyBase):
    point = BodyBase.masscenter


_r._native_install(Particle, "Particle")
_update_abstractmethods(Particle)
