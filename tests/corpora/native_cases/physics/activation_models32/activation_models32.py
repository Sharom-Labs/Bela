"""Classmethod receivers are explicit in the shared table's catalog calls."""

from _native_case_types import C, T

ZERO = C("ZerothOrderActivation")
CASES = [
    ("ZerothOrderActivation.rhs", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, T("name")], {}),
        ([42, T("name")], {}),
        ([None, 1, 2], {}),
        ([None], {"unexpected": 1}),
    )
] + [
    ("ZerothOrderActivation.with_defaults", args, kw)
    for args, kw in (
        ([ZERO], {}),
        ([ZERO, T("name")], {}),
        ([ZERO, T("m"), T("n")], {}),
        ([ZERO], {"unexpected": 1}),
    )
]
