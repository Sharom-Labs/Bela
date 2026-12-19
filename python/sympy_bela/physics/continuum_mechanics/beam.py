"""Beams, as ``sympy.physics.continuum_mechanics.beam``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.symbol import Symbol
from sympy_bela.physics.continuum_mechanics._serialization import (
    copy_view as _copy_view,
)
from sympy_bela.physics.continuum_mechanics._serialization import (
    deepcopy_view as _deepcopy_view,
)
from sympy_bela.physics.continuum_mechanics._serialization import (
    restore_legacy as _restore_legacy,
)

_beam_plot = _r._native_function("_slim_ph3_beam_plot", _sys.modules[__name__])
_beam_plot_loading_results = _r._native_function(
    "_slim_ph3_beam_plot_loading_results", _sys.modules[__name__]
)
_beam_plot_ild = _r._native_function("_slim_ph3_beam_plot_ild", _sys.modules[__name__])
_beam3d_plot = _r._native_function("_slim_ph3_beam3d_plot", _sys.modules[__name__])
_beam3d_line = _r._native_function("_slim_ph3_beam3d_line", _sys.modules[__name__])
_beam3d_plot_loading_results = _r._native_function(
    "_slim_ph3_beam3d_plot_loading_results", _sys.modules[__name__]
)

__all__ = ["Beam", "Beam3D"]

_A, _X, _ILD = Symbol("A"), Symbol("x"), Symbol("a")

_beam_init = _r._native_function("_slim_ph3_beam_init", _sys.modules[__name__])
_beam_set = _r._native_function("_slim_ph3_beam_set", _sys.modules[__name__])
_beam_str = _r._native_function("_slim_ph3_beam_str", _sys.modules[__name__])
_beam_join = _r._native_function("_slim_ph3_beam_join", _sys.modules[__name__])
_beam3d_init = _r._native_function("_slim_ph3_beam3d_init", _sys.modules[__name__])
_beam3d_set_second_moment = _r._native_function(
    "_slim_ph3_beam3d_set_second_moment", _sys.modules[__name__]
)


def _setter(name):
    return lambda self, v: _beam_set(self, name, v)


def _getter(name):
    return lambda self: getattr(self, "_" + name)


def _attribute(name):
    return property(_getter(name), _setter(name))


def _bc(kind):
    def set_bc(self, v):
        self._boundary_conditions[kind] = v

    return property(lambda self: self._boundary_conditions[kind], set_bc)


class Beam:
    # Ordinary views use the general A7 Hosted/Native instance capability.
    # No private mirror: direct __dict__ edits, copy and pickle stay live.
    def __init__(
        self,
        length,
        elastic_modulus,
        second_moment,
        area=_A,
        variable=_X,
        base_char="C",
        ild_variable=_ILD,
    ):
        _beam_init(
            self,
            length,
            elastic_modulus,
            second_moment,
            area,
            variable,
            base_char,
            ild_variable,
        )

    def __setstate__(self, state):
        _restore_legacy(self, state, _r._SharedRecord)

    def __copy__(self):
        return _copy_view(self, _beam_legacy_setter, _r._SharedRecord)

    def __deepcopy__(self, memo):
        return _deepcopy_view(self, memo, _beam_legacy_setter, _r._SharedRecord)

    def __str__(self):
        return _beam_str(self)

    reaction_loads = property(_getter("reaction_loads"))
    rotation_jumps = property(_getter("rotation_jumps"))
    deflection_jumps = property(_getter("deflection_jumps"))
    ild_shear = property(_getter("ild_shear"))
    ild_reactions = property(_getter("ild_reactions"))
    ild_rotation_jumps = property(_getter("ild_rotations_jumps"))
    ild_deflection_jumps = property(_getter("ild_deflection_jumps"))
    ild_moment = property(_getter("ild_moment"))
    length = _attribute("length")
    area = _attribute("area")
    variable = _attribute("variable")
    elastic_modulus = _attribute("elastic_modulus")
    second_moment = _attribute("second_moment")
    cross_section = _attribute("cross_section")
    boundary_conditions = property(_getter("boundary_conditions"))
    bc_shear_force = _bc("shear_force")
    bc_bending_moment = _bc("bending_moment")
    bc_slope = _bc("slope")
    bc_deflection = _bc("deflection")
    load = property(_getter("load"))
    applied_loads = property(_getter("applied_loads"))

    def join(self, beam, via="fixed"):
        return _beam_join(self, beam, via)

    def plot_shear_stress(self, subs=None):
        return _beam_plot(self, "shear_stress", subs)

    def plot_shear_force(self, subs=None):
        return _beam_plot(self, "shear_force", subs)

    def plot_bending_moment(self, subs=None):
        return _beam_plot(self, "bending_moment", subs)

    def plot_slope(self, subs=None):
        return _beam_plot(self, "slope", subs)

    def plot_deflection(self, subs=None):
        return _beam_plot(self, "deflection", subs)

    def plot_loading_results(self, subs=None):
        return _beam_plot_loading_results(self, subs)

    def plot_ild_reactions(self, subs=None):
        return _beam_plot_ild(self, "reactions", subs)

    def plot_ild_shear(self, subs=None):
        return _beam_plot_ild(self, "shear", subs)

    def plot_ild_moment(self, subs=None):
        return _beam_plot_ild(self, "moment", subs)


class Beam3D(Beam):
    def __init__(
        self,
        length,
        elastic_modulus,
        shear_modulus,
        second_moment,
        area,
        variable=_X,
    ):
        super().__init__(length, elastic_modulus, second_moment, variable)
        _beam3d_init(self, shear_modulus, area)

    shear_modulus = _attribute("shear_modulus")
    second_moment = property(_getter("second_moment"), _beam3d_set_second_moment)
    load_vector = property(_getter("load_vector"))
    moment_load_vector = property(_getter("moment_load_vector"))

    def _plot_shear_force(self, dir, subs=None):
        return _beam3d_line(self, "shear_force", dir, subs)

    def plot_shear_force(self, dir="all", subs=None):
        return _beam3d_plot(self, "shear_force", dir, subs)

    def _plot_bending_moment(self, dir, subs=None):
        return _beam3d_line(self, "bending_moment", dir, subs)

    def plot_bending_moment(self, dir="all", subs=None):
        return _beam3d_plot(self, "bending_moment", dir, subs)

    def _plot_slope(self, dir, subs=None):
        return _beam3d_line(self, "slope", dir, subs)

    def plot_slope(self, dir="all", subs=None):
        return _beam3d_plot(self, "slope", dir, subs)

    def _plot_deflection(self, dir, subs=None):
        return _beam3d_line(self, "deflection", dir, subs)

    def plot_deflection(self, dir="all", subs=None):
        return _beam3d_plot(self, "deflection", dir, subs)

    def plot_loading_results(self, dir="x", subs=None):
        return _beam3d_plot_loading_results(self, dir, subs)

    def _plot_shear_stress(self, dir, subs=None):
        return _beam3d_line(self, "shear_stress", dir, subs)

    def plot_shear_stress(self, dir="all", subs=None):
        return _beam3d_plot(self, "shear_stress", dir, subs)


_beam_legacy_setter = Beam.__dict__["__setstate__"]

_r._native_install(Beam, "Beam")
_r._native_install(Beam3D, "Beam3D")
