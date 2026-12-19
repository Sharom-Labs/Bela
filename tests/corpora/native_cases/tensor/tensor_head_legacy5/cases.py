"""Legacy tensorhead's name is one literal Symbol, not symbols() syntax."""

from _native_case_types import E, T

from _native_cases_data.tensor.tensor5.cases import L

CASES = [
    ("tensorhead", [T("A"), [L]], {}),
    ("tensorhead", [T("A,B"), [L]], {}),
    ("tensorhead", [E("H"), [L, L]], {}),
    ("tensorhead", [T("R"), [L, L, L, L], [[2, 2]]], {}),
    ("tensorhead", [T("F"), [L, L], [[2]]], {"comm": 1}),
    ("tensorhead", [T("B"), [L], [[2]]], {}),
    ("tensorhead", [1, [L]], {}),
    ("tensorhead", [None, [L]], {}),
]
