"""Register the existing live sparse term iterator through the common table."""

from _native_case_types import DP, OB, RG, X

OWNED = OB(
    "sympy.polys.rings.PolyElement",
    RG("QQ[x,y]"),
    {
        (2, 0): X("QQ", "1"),
        (0, 0): X("QQ", "2"),
        (1, 1): X("QQ", "1/3"),
    },
)
CASES = [
    ("PolyElement.iterterms", [OWNED], {}),
    ("PolyElement.iterterms", [X(DP("QQ", "x", "y"), "x**2+x*y/3+2")], {}),
]
