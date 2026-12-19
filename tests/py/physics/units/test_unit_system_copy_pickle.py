"""UnitSystem copy, deepcopy and pickle against SymPy."""

import copy
import pickle

import pytest
import sympy.physics.units as source
from sympy.physics.units.unitsystem import UnitSystem as SourceUnitSystem
from sympy_bela.sympy.physics.units import Dimension, DimensionSystem, Quantity
from sympy_bela.sympy.physics.units.unitsystem import UnitSystem


@pytest.fixture(autouse=True)
def restore_registries():
    actual, expected = UnitSystem._unit_systems, SourceUnitSystem._unit_systems
    old_actual, old_expected = actual.copy(), expected.copy()
    try:
        yield
    finally:
        actual.clear()
        actual.update(old_actual)
        expected.clear()
        expected.update(old_expected)


def make(source_api=False):
    api, cls = (source, SourceUnitSystem) if source_api else (None, UnitSystem)
    dimension = (api.Dimension if api else Dimension)("ph2_length")
    quantity = (api.Quantity if api else Quantity)("ph2_length_unit")
    ds = (api.DimensionSystem if api else DimensionSystem)([dimension])
    system = cls((quantity,), name="ph2_spike", dimension_system=ds)
    system.set_quantity_dimension(quantity, dimension)
    system.set_quantity_scale_factor(quantity, 1)
    return system, quantity, dimension


def observe(system, quantity):
    return (
        system.name,
        system.descr,
        tuple(map(str, system._base_units)),
        str(system.get_quantity_dimension(quantity)),
        str(system.get_quantity_scale_factor(quantity)),
    )


def test_shallow_copy_preserves_nested_aliases():
    system, q, _ = make()
    expected, sq, _ = make(True)
    actual_copy, source_copy = copy.copy(system), copy.copy(expected)
    assert actual_copy is not system
    assert observe(actual_copy, q) == observe(source_copy, sq)
    actual_copy.name = source_copy.name = "copy"
    assert system.name == expected.name == "ph2_spike"


@pytest.mark.parametrize("protocol", range(6))
def test_deepcopy_and_pickle(protocol):
    system, q, _ = make()
    expected, sq, _ = make(True)
    if protocol < 2:
        errors = []
        for original in (system, expected):
            with pytest.raises(NotImplementedError) as caught:
                pickle.dumps(original, protocol)
            errors.append(str(caught.value))
        assert errors[0] == errors[1]
        return
    for actual, control in (
        (copy.deepcopy(system), copy.deepcopy(expected)),
        (
            pickle.loads(pickle.dumps(system, protocol)),
            pickle.loads(pickle.dumps(expected, protocol)),
        ),
    ):
        assert observe(actual, q) == observe(system, q)
        assert observe(actual, q)[:3] == (
            control.name,
            control.descr,
            tuple(map(str, control._base_units)),
        )
        # SymPy loses DimensionSystem's local maps on reconstruction. The
        # installed bela shared record preserves them; do not change that
        # pre-existing behaviour as part of dispatch retirement.
        with pytest.raises(AttributeError, match="_quantity_dimension_map"):
            control.get_quantity_dimension(sq)
        assert actual._quantity_scale_factors is not system._quantity_scale_factors
        actual.name = control.name = "copy"
        assert system.name == expected.name == "ph2_spike"
