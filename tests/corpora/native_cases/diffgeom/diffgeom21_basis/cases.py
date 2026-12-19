"""Reviewed basis selectors on native-constructible manifolds and systems."""

from _native_case_types import OB, E, T


def _system(dimension, symbols=None):
    """PRIVATE_FUNCTIONS: construct genuine public owners on both adapters."""
    manifold = OB("sympy.diffgeom.diffgeom.Manifold", T("M"), dimension)
    patch = OB("sympy.diffgeom.diffgeom.Patch", T("P"), manifold)
    args = [T("C"), patch]
    if symbols is not None:
        args.append(symbols)
    return OB("sympy.diffgeom.diffgeom.CoordSystem", *args)


CASES = []
for dimension, symbols in (
    (0, None),
    (1, None),
    (2, [E("x"), E("y")]),
    (3, [E("u"), E("v"), E("w")]),
):
    system = _system(dimension, symbols)
    for singular, plural in (
        ("base_scalar", "base_scalars"),
        ("base_vector", "base_vectors"),
        ("base_oneform", "base_oneforms"),
    ):
        CASES.append((f"CoordSystem.{plural}", [system], {}))
        if dimension:
            for index in range(dimension):
                CASES.append((f"CoordSystem.{singular}", [system, index], {}))
            CASES.append((f"CoordSystem.{singular}", [system, -1], {}))
            CASES.append((f"CoordSystem.{singular}", [system, None], {}))
