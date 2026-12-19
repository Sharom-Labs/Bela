"""Exact 9j sums; precision cases retain adopted #27974 corrections."""

from _native_case_types import E

FIRST = [1, 1, 1, 1, 1, 1, 1, 1, 0]
HALF = [E("1 / 2"), E("1 / 2"), 0, E("1 / 2"), E("3 / 2"), 1, 0, 1, 1]
CASES = [
    ("wigner_9j", args, {"prec": p}) for args in [FIRST, HALF] for p in [None, 0, 64]
]
CASES += [
    ("wigner_9j", [0] * 9, {"prec": 15}),
    ("wigner_9j", [1] * 9, {"prec": 15}),
    ("wigner_9j", [2] * 9, {}),
    ("wigner_9j", [E("Rational(1,3)")] * 9, {}),
]
