"""Point.coords with default and explicit systems, including noncolumn input."""

from _native_case_types import OB, E, M, T


def _system():
    """PRIVATE_FUNCTIONS: construct a genuine symbolic coordinate system."""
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
    point = OB("sympy.diffgeom.diffgeom.Point", _system(), coordinates)
    CASES.append(("DiffgeomPoint.coords", [point], {}))
    CASES.append(("DiffgeomPoint.coords", [point, None], {}))
    CASES.append(("DiffgeomPoint.coords", [point, _system()], {}))
