"""Positional k-subsets: ordering, duplicates, boundaries and errors."""

from _native_case_types import T

CASES = [
    ("ksubsets", [[1, 2, 3], 2], {}),
    ("ksubsets", [[1, 1, 2], 2], {}),
    ("ksubsets", [[], 0], {}),
    ("ksubsets", [[1], 0], {}),
    ("ksubsets", [[1], 3], {}),
    ("ksubsets", [[1], -1], {}),
    ("ksubsets", [4, 2], {}),
    ("ksubsets", [[1], 1.5], {}),
    ("ksubsets", [[1], 2**70], {}),
    ("ksubsets", [[], 2**63 - 1], {}),
    ("ksubsets", [T("abc"), 2], {}),
]
