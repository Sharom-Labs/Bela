"""Coordinate-system transformation equations and their inverses.

Rotations (#28771): passive basis rotation and active coordinate equations
differ.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as s
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.vector import CoordSys3D


def test_original_cartesian_rotation_transformation_equations():
    alpha = s.symbols("alpha")
    parent = CoordSys3D("A")
    child = parent.orient_new_axis("B", alpha, parent.k)
    xa, ya, za = parent.base_scalars()
    xb, yb, zb = child.base_scalars()
    assert child.transformation_from_parent() == s.Matrix(
        [
            xa * s.cos(alpha) + ya * s.sin(alpha),
            -xa * s.sin(alpha) + ya * s.cos(alpha),
            za,
        ]
    )
    assert child.transformation_to_parent() == (
        xb * s.cos(alpha) - yb * s.sin(alpha),
        xb * s.sin(alpha) + yb * s.cos(alpha),
        zb,
    )


@pytest.mark.parametrize("axis", [0, 1, 2])
@pytest.mark.parametrize("sign", [-1, 1])
def test_quarter_turns_with_translation_and_scalar_maps(axis, sign):
    parent = CoordSys3D("laboratory", variable_names=("u", "v", "w"))
    axes = parent.base_vectors()
    offset = (3, -2, 5)
    location = sum((offset[i] * axes[i] for i in range(3)), 0 * axes[0])
    child = parent.orient_new_axis(
        "instrument", sign * s.pi / 2, axes[axis], location=location
    )
    coordinates = child.base_scalars()
    unit = tuple(int(i == axis) for i in range(3))
    # Rodrigues' formula at a quarter turn: e x v + e(e.v), with the
    # cross-product sign reversed for a clockwise turn. No rotation helper.
    cross = (
        unit[1] * coordinates[2] - unit[2] * coordinates[1],
        unit[2] * coordinates[0] - unit[0] * coordinates[2],
        unit[0] * coordinates[1] - unit[1] * coordinates[0],
    )
    projection = sum(unit[i] * coordinates[i] for i in range(3))
    expected = tuple(
        offset[i] + sign * cross[i] + unit[i] * projection for i in range(3)
    )
    forward = child.transformation_to_parent()
    inverse = child.transformation_from_parent()
    assert forward == expected
    scalar_map = child.scalar_map(parent)
    assert tuple(inverse) == tuple(scalar_map[coordinate] for coordinate in coordinates)
    assert (
        tuple(
            term.subs(dict(zip(coordinates, inverse)), simultaneous=True)
            for term in forward
        )
        == parent.base_scalars()
    )
    assert (
        tuple(
            term.subs(dict(zip(parent.base_scalars(), forward)), simultaneous=True)
            for term in inverse
        )
        == coordinates
    )


def test_inverse_functions_retain_their_coordinate_system():
    results = []
    for lib in (sympy, sympy_bela):
        vector = importlib.import_module(lib.__name__ + ".vector")
        parent = vector.CoordSys3D("C")
        systems = [
            parent.locate_new("D", parent.i),
            parent.create_new("S", "spherical"),
        ]
        output = []
        for system in systems:
            function = system.transformation_from_parent_function()
            assert callable(function)
            output.append((str(function(1, 0, 0)), str(function(x=2, y=0, z=0))))
        results.append(output)
    assert results[0] == results[1]


def test_initialized_equation_inverse():
    results = []
    for lib in (sympy, sympy_bela):
        vector = importlib.import_module(lib.__name__ + ".vector")
        x, y, z = lib.symbols("x y z")
        system = vector.CoordSys3D("L", ((x, y, z), (x, y, z)))
        # SymPy computes the inverse of user-supplied equations only here.
        system._calculate_inv_trans_equations()
        function = system.transformation_from_parent_function()
        results.append(str(function(1, 2, 3)))
    assert results[0] == results[1]
