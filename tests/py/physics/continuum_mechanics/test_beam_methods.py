"""Beam load history, boundary lists, user overrides and hinge errors
against SymPy."""

import copy

import pytest
from sympy.physics.continuum_mechanics.beam import Beam as Reference
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam


def test_load_mutations_keep_history_and_partial_error_order():
    b = Beam(5, 2, 3)
    expected = Reference(5, 2, 3)
    history = b.applied_loads
    b.apply_load(3, 1, 0, end=4)
    expected.apply_load(3, 1, 0, end=4)
    assert str(b.load) == str(expected.load)
    assert history is b.applied_loads and type(history) is list
    assert str(history) == str(expected.applied_loads)
    detached = copy.deepcopy(b)
    b.remove_load(3, 1, 0, end=4)
    expected.remove_load(3, 1, 0, end=4)
    assert b.load == 0 and history == []
    assert len(detached.applied_loads) == 1
    for operation in (expected.apply_load, b.apply_load):
        with pytest.raises(ValueError, match="end"):
            operation(2, 1, -1, end=4)
    assert str(b.load) == str(expected.load)
    assert str(history) == str(expected.applied_loads)


@pytest.mark.parametrize("method", ["slope", "deflection", "max_deflection"])
def test_live_boundary_list_mutation(method):
    b, expected = Beam(5, 2, 3), Reference(5, 2, 3)
    for obj in (b, expected):
        obj.apply_load(3, 0, -1)
        obj.apply_load(-3, 5, -1)
        obj.bc_deflection = [(0, 0), (5, 0)]
    alias = b.bc_deflection
    for value in (0, 1):
        alias[0] = (0, value)
        expected.bc_deflection[0] = (0, value)
        assert str(getattr(b, method)()) == str(getattr(expected, method)())


def test_curve_override_is_a_genuine_user_callback():
    class UserBeam(Beam):
        def deflection(self):
            return self.variable**3

    b = UserBeam(5, 2, 3)
    assert b.slope() == 3 * b.variable**2


@pytest.mark.parametrize(
    "method", ["apply_support", "apply_rotation_hinge", "apply_sliding_hinge"]
)
def test_support_and_hinge_updates(method):
    b, expected = Beam(5, 2, 3), Reference(5, 2, 3)
    result = getattr(b, method)(2)
    assert str(result) == str(getattr(expected, method)(2))
    assert str(b.load) == str(expected.load)
    assert str(b.boundary_conditions) == str(expected.boundary_conditions)


def test_outside_joined_hinge_preserves_partial_mutations_and_type_error():
    import sympy
    import sympy_bela.sympy as sympy_bela

    b = Beam(2, sympy_bela.Symbol("E"), 3).join(Beam(3, sympy_bela.Symbol("E"), 5))
    expected = Reference(2, sympy.Symbol("E"), 3).join(
        Reference(3, sympy.Symbol("E"), 5)
    )
    with pytest.raises(TypeError) as reference_error:
        expected.apply_rotation_hinge(10)
    with pytest.raises(TypeError) as observed:
        b.apply_rotation_hinge(10)
    assert str(observed.value) == str(reference_error.value)
    assert str(b.applied_loads) == str(expected.applied_loads)
