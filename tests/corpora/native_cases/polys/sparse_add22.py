"""Sparse source addition: scalar/reflected paths, cancellation and rings."""

from _native_case_types import DP, OB, RG, E, X

R = DP("QQ", "x", "y")
P = X(R, "x**2+x*y/3+2")
Q = X(R, "-x**2+2*y-2")
CASES = [
    ("PolyElement.__add__", [P, Q], {}),
    ("PolyElement.__add__", [P, 0], {}),
    ("PolyElement.__add__", [P, -2], {}),
    ("PolyElement.__add__", [P, E("Rational(2,3)")], {}),
    ("PolyElement.__add__", [P, E("Symbol('z')")], {}),
    ("PolyElement.__add__", [P, X(DP("ZZ", "z"), "z")], {}),
    (
        "PolyElement.__add__",
        [
            OB(
                "sympy.polys.rings.PolyElement",
                RG("QQ[x,y]"),
                {(1, 0): X("QQ", "2"), (0, 0): X("QQ", "-3")},
            ),
            3,
        ],
        {},
    ),
    ("PolyElement.__radd__", [P, 0], {}),
    ("PolyElement.__radd__", [P, -2], {}),
    ("PolyElement.__radd__", [P, E("Rational(2,3)")], {}),
    ("PolyElement.__radd__", [P, X("QQ", "1/3")], {}),
    ("PolyElement.__radd__", [P, E("Symbol('z')")], {}),
]
