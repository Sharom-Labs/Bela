"""Sparse power: nominal mutable owners, all algorithm branches and errors."""

from _native_case_types import DP, OB, RG, E, X

P = X(DP("QQ", "x", "y"), "x+y+2")
OWNED = OB(
    "sympy.polys.rings.PolyElement",
    RG("QQ[x,y]"),
    {(1, 0): X("QQ", "1"), (0, 1): X("QQ", "2"), (0, 0): X("QQ", "3")},
)
CASES = [
    ("PolyElement.__pow__", [point, exponent], {})
    for point in [P, OWNED]
    for exponent in [0, 1, 2, 3, 4, 7, True, -1, 1.5, E("Integer(2)")]
]
CASES += [
    ("PolyElement.__pow__", [X(DP("QQ", "x"), "0"), 0], {}),
    ("PolyElement.__pow__", [X(DP("QQ", "x"), "2*x**3"), 5], {}),
    ("PolyElement.__pow__", [X(DP("QQ", "x"), "x**5+x**4+x**3+x**2+x+1"), 5], {}),
]
