"""Reviewed live/native Jacobians: nontrivial linear and polar maps, shapes/errors."""

from _native_case_types import OB, E, M, T

from ..diffgeom21_transform.cases import _systems

CASES = []
for left, right in ((0, 0), (0, 1), (1, 0), (1, 1)):
    systems = _systems()
    for name in ("CoordSystem.jacobian", "CoordSystem.jacobian_determinant"):
        for coordinates in (
            None,
            [5, 3],
            [E("a"), E("b")],
            [7],
            [],
            [3, 4, 5],
            M("((3,4),)"),
        ):
            CASES.append((name, [systems[left], systems[right], coordinates], {}))
patch = OB(
    "sympy.diffgeom.diffgeom.Patch",
    T("P"),
    OB("sympy.diffgeom.diffgeom.Manifold", T("M"), 2),
)
relations = {
    (T("P"), T("R")): (
        [E("rho"), E("theta")],
        [E("rho*cos(theta)"), E("rho*sin(theta)")],
    )
}
p = OB(
    "sympy.diffgeom.diffgeom.CoordSystem",
    T("P"),
    patch,
    [E("rho"), E("theta")],
    relations,
)
r = OB(
    "sympy.diffgeom.diffgeom.CoordSystem", T("R"), patch, [E("x"), E("y")], relations
)
for name in ("CoordSystem.jacobian", "CoordSystem.jacobian_determinant"):
    for coordinates in (None, [2, 0], [E("a"), E("b")]):
        CASES.append((name, [p, r, coordinates], {}))
    CASES.append((name, [p, r, 4], {}))
