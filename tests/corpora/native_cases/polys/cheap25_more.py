"""Existing raw coefficient-remainder policy shared by both adapters."""

from _native_case_types import E

CASES = [
    (name, [data, modulus], {})
    for name in ("gf_trunc", "gf_from_int_poly")
    for data, modulus in [
        ([7, -2, 3], 5),
        ([5, 10, 3, 0], 5),
        ([], 5),
        ([5, 10], 5),
        ((7, -2, 3), -5),
        ([2**100 + 3, -(2**100)], 2**70 + 1),
        ([E("x"), E("x + 1")], 5),
        ([1], 0),
    ]
]
