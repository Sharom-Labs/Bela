"""Ordered arithmetic, not integer coercion or a sequence-index shortcut."""

from _native_case_types import E, T

CASES = [
    ("flip_index", [i, n], {})
    for i, n in (
        (0, 3),
        (2, 3),
        (-1, 3),
        (5, 3),
        (1.5, 4.5),
        (False, True),
        (2, 2**100),
        (E("i"), E("n")),
        (T("1"), 3),
        (0, T("3")),
        (None, 3),
        ([1], 3),
    )
]
CASES += [("flip_index", [], {}), ("flip_index", [0, 3], {"unexpected": True})]
