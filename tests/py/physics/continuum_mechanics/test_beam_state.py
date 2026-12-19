"""Nested Beam state has live builtin views, not copied C snapshots."""

import copy
import pickle

import pytest
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam


@pytest.mark.parametrize(
    "clone", [copy.deepcopy, lambda b: pickle.loads(pickle.dumps(b))]
)
def test_independent_copy_and_pickle(clone):
    original = Beam(5, 2, 3)
    shared = [(0, 0)]
    original.bc_slope = shared
    original.bc_deflection = shared
    copied = clone(original)
    assert copied.bc_slope is copied.bc_deflection
    assert copied.bc_slope is not shared
    copied.bc_slope.append((5, 2))
    assert original.bc_slope == [(0, 0)]
    original.apply_load(3, 1, -1)
    assert copied.applied_loads == []


def test_shallow_copy_detaches_scalars_but_shares_containers():
    original = Beam(5, 2, 3)
    original.apply_load(3, 1, -1)
    copied = copy.copy(original)
    assert copied is not original
    assert copied.applied_loads is original.applied_loads
    assert copied.boundary_conditions is original.boundary_conditions
    copied.length = 7
    assert original.length == 5 and copied.length == 7
    copied.bc_slope.append((0, 1))
    assert original.bc_slope == [(0, 1)]


def test_missing_fields_still_raise_attribute_error():
    beam = Beam(5, 2, 3)
    with pytest.raises(AttributeError, match="Beam.*_rotation_jumps"):
        _ = beam.rotation_jumps
