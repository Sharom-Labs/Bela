"""Direct, inverse and identity transformations on public native owners."""

from _native_case_types import OB, E, M, T


def _systems():
    """PRIVATE_FUNCTIONS: two systems sharing an exact invertible relation."""
    patch = OB(
        "sympy.diffgeom.diffgeom.Patch",
        T("P"),
        OB("sympy.diffgeom.diffgeom.Manifold", T("M"), 2),
    )
    relations = {(T("C"), T("D")): ([E("x"), E("y")], [E("2*x+y"), E("x-y")])}
    return (
        OB(
            "sympy.diffgeom.diffgeom.CoordSystem",
            T("C"),
            patch,
            [E("x"), E("y")],
            relations,
        ),
        OB(
            "sympy.diffgeom.diffgeom.CoordSystem",
            T("D"),
            patch,
            [E("u"), E("v")],
            relations,
        ),
    )


CASES = []
for left, right in ((0, 0), (0, 1), (1, 0), (1, 1)):
    systems = _systems()
    CASES.append(("CoordSystem.transformation", [systems[left], systems[right]], {}))
    for coordinates in (None, [5, 3], [E("a"), E("b")], M("((5, 3),)")):
        CASES.append(
            ("CoordSystem.transform", [systems[left], systems[right], coordinates], {})
        )
