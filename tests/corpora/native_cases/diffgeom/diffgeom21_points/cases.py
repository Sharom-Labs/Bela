"""Point helpers retain coordinate matrix shape and use live coords methods."""

from _native_case_types import OB, E, M, T


def _system():
    """PRIVATE_FUNCTIONS: a real two-dimensional coordinate-system fixture."""
    return OB(
        "sympy.diffgeom.diffgeom.CoordSystem",
        T("C"),
        OB(
            "sympy.diffgeom.diffgeom.Patch",
            T("P"),
            OB("sympy.diffgeom.diffgeom.Manifold", T("M"), 2),
        ),
        [E("x"), E("y")],
    )


CASES = []
for coordinates in (
    [],
    [1, 2],
    [[1, 2]],
    [[1], [2]],
    [[1, 2], [3, 4]],
    [E("x+1"), E("sin(y)")],
    M("((1, 2),)"),
):
    CASES.append(("CoordSystem.point", [_system(), coordinates], {}))
    point = OB("sympy.diffgeom.diffgeom.Point", _system(), coordinates)
    CASES.append(("CoordSystem.point_to_coords", [_system(), point], {}))
