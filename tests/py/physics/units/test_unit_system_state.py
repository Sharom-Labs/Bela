"""UnitSystem copy, pickle and dimension-system state."""

import copy
import pickle

import pytest
from sympy_bela.sympy.physics.units import Dimension, DimensionSystem, Quantity, UnitSystem


def model():
    dimension = Dimension("owned_length")
    dimensions = DimensionSystem((dimension,))
    unit = Quantity("owned_metre")
    return UnitSystem((unit,), dimension_system=dimensions), unit, dimension


def test_shallow_copy_detaches_scalars_but_shares_maps():
    system, unit, dimension = model()
    system.set_quantity_dimension(unit, dimension)
    duplicate = copy.copy(system)
    duplicate.name = "independent"
    assert system.name == ""


@pytest.mark.parametrize(
    "duplicate", [copy.deepcopy, lambda obj: pickle.loads(pickle.dumps(obj))]
)
def test_deep_copies_keep_quantity_dimensions(duplicate):
    system, unit, dimension = model()
    system.set_quantity_dimension(unit, dimension)
    result = duplicate(system)
    assert result is not system
    assert result.get_quantity_dimension(unit) == dimension
    result.name = "independent"
    assert system.name == ""


def test_getter_retains_actual_dimension_system_after_cache_clear():
    from sympy_bela.sympy.core.cache import clear_cache

    system, unit, dimension = model()
    system.get_dimension_system().set_quantity_dimension(unit, dimension)
    clear_cache()
    assert system.get_dimension_system().get_quantity_dimension(unit) == dimension


def test_uninitialized_field_has_source_attribute_error():
    system = UnitSystem.__new__(UnitSystem)
    with pytest.raises(
        AttributeError, match="'UnitSystem' object has no attribute 'name'"
    ):
        _ = system.name
