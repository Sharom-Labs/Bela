"""Cables, as ``sympy.physics.continuum_mechanics.cable``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import Symbol, sympify  # noqa: F401 - live source globals

_cable_init = _r._native_function("_slim_ph3_cable_init", _sys.modules[__name__])
_cable_plot_tension_plan = _r._native_function(
    "_slim_ph3_cable_plot_tension_plan", _sys.modules[__name__]
)

_cable_draw = _r._native_function("_slim_ph3_cable_draw", _sys.modules[__name__])

__all__ = ["Cable"]


class Cable:
    def __init__(self, support_1, support_2):
        _cable_init(self, support_1, support_2)

    supports = property(lambda self: self._supports)
    left_support = property(lambda self: self._left_support)
    right_support = property(lambda self: self._right_support)
    loads = property(lambda self: self._loads)
    loads_position = property(lambda self: self._loads_position)
    length = property(lambda self: self._length)
    reaction_loads = property(lambda self: self._reaction_loads)
    tension = property(lambda self: self._tension)

    def draw(self):
        return _cable_draw(self)

    def plot_tension(self):
        expression, interval = _cable_plot_tension_plan(self)
        from sympy_bela.plotting.plot import plot

        return plot(expression, interval, show=False)


_r._native_install(Cable, "Cable")
