"""Optical deviation binding; scalar/geometry math has dedicated C and Python tests."""

CASES = [
    ("deviation", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1, 2], {}),
        ([None, 1, 2], {"unknown": True}),
    )
]

from _native_case_types import E

CASES += [("deviation", [E("pi/6"), 1, 2], {})]
