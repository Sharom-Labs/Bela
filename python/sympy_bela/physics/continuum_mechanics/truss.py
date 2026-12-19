"""Planar trusses, as ``sympy.physics.continuum_mechanics.truss``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime

_truss_draw = _r._native_function("_slim_ph3_truss_draw", _sys.modules[__name__])

__all__ = ["Truss"]

_KEY = "sympy.physics.continuum_mechanics.truss.Truss"


class Truss:
    """A planar truss with ordinary, aliased Python list/dict state."""

    nodes = property(lambda self: _runtime.obj_property(self, _KEY, "nodes"))
    node_labels = property(
        lambda self: _runtime.obj_property(self, _KEY, "node_labels")
    )
    node_positions = property(
        lambda self: _runtime.obj_property(self, _KEY, "node_positions")
    )
    members = property(lambda self: _runtime.obj_property(self, _KEY, "members"))
    member_lengths = property(
        lambda self: _runtime.obj_property(self, _KEY, "member_lengths")
    )
    supports = property(lambda self: _runtime.obj_property(self, _KEY, "supports"))
    loads = property(lambda self: _runtime.obj_property(self, _KEY, "loads"))
    reaction_loads = property(
        lambda self: _runtime.obj_property(self, _KEY, "reaction_loads")
    )
    internal_forces = property(
        lambda self: _runtime.obj_property(self, _KEY, "internal_forces")
    )

    def draw(self, subs_dict=None):
        return _truss_draw(self, subs_dict)


_r._native_install(Truss, "Truss")
