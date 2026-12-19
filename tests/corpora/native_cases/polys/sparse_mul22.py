"""Sparse source multiplication: actual ring, ground and reflected paths."""

from _native_case_types import DP, E, X

R = DP("QQ", "x", "y")
P = X(R, "x**2+x*y/3+2")
CASES = [
    ("PolyElement.__mul__", [P, X(R, "x-y")], {}),
    ("PolyElement.__mul__", [P, 0], {}),
    ("PolyElement.__mul__", [P, -2], {}),
    ("PolyElement.__mul__", [P, E("Rational(2,3)")], {}),
    ("PolyElement.__mul__", [P, E("Symbol('z')")], {}),
    ("PolyElement.__mul__", [P, X(DP("ZZ", "z"), "z")], {}),
    ("PolyElement.__rmul__", [P, 0], {}),
    ("PolyElement.__rmul__", [P, -2], {}),
    ("PolyElement.__rmul__", [P, X("QQ", "2/3")], {}),
    ("PolyElement.__rmul__", [P, E("Rational(2,3)")], {}),
    ("PolyElement.__rmul__", [P, E("Symbol('z')")], {}),
]
