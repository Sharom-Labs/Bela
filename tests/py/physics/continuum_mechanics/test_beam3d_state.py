"""Beam3D's vector, dictionary and solved-curve aliases share one owner."""

import copy
import pickle

from sympy.physics.continuum_mechanics.beam import Beam3D as Reference
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam3D


def test_owned_vector_and_torsion_aliases_copy_and_pickle():
    b, expected = Beam3D(5, 2, 5, 3, 4), Reference(5, 2, 5, 3, 4)
    deep = copy.deepcopy(b)
    for method, args in (
        ("apply_load", (3, 1, 0, "y")),
        ("apply_load", (2, 2, -1, "z")),
        ("apply_moment_load", (4, 0, -2, "x")),
        ("apply_moment_load", (5, 1, 0, "z")),
    ):
        getattr(b, method)(*args)
        getattr(expected, method)(*args)
    assert str(b.load_vector) == str(expected.load_vector)
    assert str(b.moment_load_vector) == str(expected.moment_load_vector)
    assert deep.load_vector == [0, 0, 0]
    restored = pickle.loads(pickle.dumps(b))
    assert str(restored.load_vector) == str(b.load_vector)
    restored.apply_load(2, 0, 0, "x")
    assert b.load_vector[0] == 0


def test_support_maps_and_boundary_lists_remain_live():
    b, expected = Beam3D(5, 2, 5, 3, 4), Reference(5, 2, 5, 3, 4)
    for position, kind in ((0, "pin"), (5, "fixed")):
        b.apply_support(position, kind)
        expected.apply_support(position, kind)
    assert str(b.reaction_loads) == str(expected.reaction_loads)
    assert str(b.bc_deflection) == str(expected.bc_deflection)
    assert str(b.bc_slope) == str(expected.bc_slope)


def test_solved_vectors_are_updated_in_place():
    b, expected = Beam3D(5, 2, 5, [3, 4], 4), Reference(5, 2, 5, [3, 4], 4)
    b.apply_load(2, 0, 0, "y")
    expected.apply_load(2, 0, 0, "y")
    b.solve_slope_deflection()
    expected.solve_slope_deflection()
    assert str(b.slope()) == str(expected.slope())
    assert str(b.deflection()) == str(expected.deflection())
