"""In-place ground scaling, including source generator nonmutation."""

from _native_case_types import DP, X

CASES = [
    ("PolyElement.imul_num", [X(DP("QQ", "x"), expression), coefficient], {})
    for expression in ["x", "x+1", "0"]
    for coefficient in [0, 2, -3]
]
