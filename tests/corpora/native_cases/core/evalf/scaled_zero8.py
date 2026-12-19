"""Raw scaled-zero integers, nested tuples and validation."""

from _native_case_types import E

CASES = [
    ("scaled_zero", [value], {})
    for value in (0, 1, -7, 100, 10**30, True, False, None, 1.0, E("Integer(3)"))
]
CASES += [
    ("scaled_zero", [100, sign], {})
    for sign in (-1, 1, 1.0, -1.0, True, False, 0, 2, None, E("S.One"))
]
CASES += [
    ("scaled_zero", [value], {})
    for value in (
        ([0], 1, 100, 1),
        ([1], 1, -5, 1),
        ([], 1, 1, 1),
        ([0], 2, 10, 2),
        ([0], 1, 10, 2),
        (0, 1, 10, 1),
        (0, 1),
    )
]
CASES += [("scaled_zero", [([1], 1, 100, 1), 0], {})]
