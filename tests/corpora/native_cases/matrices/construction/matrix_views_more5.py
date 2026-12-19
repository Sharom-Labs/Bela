"""Explicit companion matrices, constructed as portable table values."""

from _native_case_types import ST, E, K

CASES = [
    (
        "CompanionMatrix.as_explicit",
        [ST("_companion_matrix", ST("Poly.__new__", K("Poly"), E(poly), E("x")))],
        {},
    )
    for poly in ["x - 2", "x**2 + 2*x + 3", "x**3 + x + 1", "x**2 + y*x + z"]
]
