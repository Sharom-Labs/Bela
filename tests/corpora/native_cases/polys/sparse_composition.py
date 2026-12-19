"""Composition through shared polynomial carriers, including repeated keys."""
from _native_case_types import DP, X

R = DP("QQ", "x", "y")
x, y = X(R, "x"), X(R, "y")
f = X(R, "x+2*y")
CASES = [
    ("PolyElement.compose", [f, x, y], {}),
    ("PolyElement.compose", [f, [(x, y), (y, x)]], {}),
    ("PolyElement.compose", [f, [(x, y), (x, 1)]], {}),
    ("PolyElement.compose", [f, []], {}),
    ("PolyElement.compose", [X(R, "0"), x, 2], {}),
]
