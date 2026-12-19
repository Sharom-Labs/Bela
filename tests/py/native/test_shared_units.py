"""Unit registries remain live mappings across both native adapters."""

import pytest
from sympy_bela.sympy.physics.units import Dimension, Quantity, meter
from sympy_bela.sympy.physics.units.dimensions import _QuantityMapper


def test_registry_finalizer_can_reenter_without_a_mutex_held():
    mapping = _QuantityMapper._quantity_dimension_global
    q, other = Quantity("native_finalizer_unit"), Quantity("native_finalizer_other")
    observed = []

    class Finalizer:
        def __del__(self):
            observed.append(mapping[q])
            other.set_global_dimension(Dimension("finalizer_dimension"))

    try:
        q.set_global_dimension(Finalizer())
        d = Dimension("replacement_dimension")
        q.set_global_dimension(d)
        assert observed == [d]
        assert mapping[other] == Dimension("finalizer_dimension")
    finally:
        del mapping[q]
        del mapping[other]


def test_global_relative_scale_factor_sets_scale_and_dimension():
    q = Quantity("native_scale_registry_unit")
    scales = _QuantityMapper._quantity_scale_factors_global
    equivalent = _QuantityMapper._quantity_dimensional_equivalence_map_global
    try:
        q.set_global_relative_scale_factor(3, meter)
        assert q.scale_factor == 3 * meter.scale_factor
        assert q.dimension == meter.dimension
    finally:
        del scales[q]
        del equivalent[q]


def test_unhashable_quantity_key_raises():
    with pytest.raises(TypeError, match="unhashable type: 'list'"):
        Quantity.set_global_dimension([], Dimension("invalid_key_dimension"))
