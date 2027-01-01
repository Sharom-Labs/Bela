"""scalar_potential undoes gradient in curvilinear systems."""

import pytest
from sympy_bela.sympy import simplify, sin
from sympy_bela.sympy.vector import CoordSys3D, gradient, scalar_potential

C = CoordSys3D("C")
Y = C.create_new("Y", transformation="cylindrical")
S = C.create_new("S", transformation="spherical")


@pytest.mark.parametrize(
    "system, potential",
    [
        (Y, Y.r**2 * Y.theta),
        (Y, Y.r**2 * Y.theta * Y.z + Y.z**2),
        (S, S.r * S.theta),
        (S, S.r**2 * sin(S.theta)),
        (S, S.r**2 * S.theta * S.phi),
        (C, C.x**2 * C.y + C.z),
    ],
)
def test_potential_of_gradient(system, potential):
    found = scalar_potential(gradient(potential), system)
    assert simplify(found - potential) == 0
