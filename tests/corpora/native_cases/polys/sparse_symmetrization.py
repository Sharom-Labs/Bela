"""Symmetrization values and mappings through the shared operation table."""
from _native_case_types import DP, X

R = DP("QQ", "x", "y")
CASES = [
    ("PolyElement.symmetrize", [X(R, expression)], {})
    for expression in ["x**2+y**2", "x**2-y**2", "x+y", "0", "2"]
]
CASES += [
    ("PolyElement.symmetrize", [X(DP("QQ", "x"), "x**2+x")], {}),
]
