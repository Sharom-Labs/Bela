"""Coherent unit systems over general, shared instance and class state."""
# Source globals are read by the shared kernels.
# ruff: noqa: F401

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.add import Add
from sympy_bela.core.function import Derivative, Function
from sympy_bela.core.mul import Mul
from sympy_bela.core.power import Pow
from sympy_bela.core.singleton import S
from sympy_bela.physics.units.quantities import Quantity

from ._state import copy_view as _copy_view
from ._state import field as _field
from .dimensions import Dimension, _QuantityMapper


class UnitSystem(_QuantityMapper):
    # The general operation kernels use ordinary attribute protocols. Keep the
    # established engine-owned field backing and its public transport handle:
    # C field access and retained mapper views must share this same state.
    __copy__ = _copy_view
    _shared_state = _field("UnitSystem", "_shared_state")
    name = _field("UnitSystem", "name")
    descr = _field("UnitSystem", "descr")
    _base_units = _field("UnitSystem", "_base_units")
    _units = _field("UnitSystem", "_units")
    _dimension_system = _field("UnitSystem", "_dimension_system")
    _derived_units = _field("UnitSystem", "_derived_units")
    _quantity_dimension_map = _field("UnitSystem", "_quantity_dimension_map")
    _quantity_scale_factors = _field("UnitSystem", "_quantity_scale_factors")

    _unit_systems = {}  # noqa: RUF012 - source class registry

    @property
    def dim(self):
        return len(self._base_units)

    @property
    def is_consistent(self):
        return self.get_dimension_system().is_consistent

    @property
    def derived_units(self):
        return self._derived_units


_r._native_install(UnitSystem, "UnitSystem")
