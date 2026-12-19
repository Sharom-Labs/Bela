"""Raw matrix-slice bounds, reverse steps, and symbolic comparisons."""

from _native_case_types import E

CASES = [
    ("normalize", [value, size], {})
    for value, size in (
        (0, 10),
        (2, 10),
        (-1, 10),
        (-20, 10),
        ((0, 5), 10),
        ((0, 5, 1), 10),
        ((0, 5, 0), 10),
        ((-3, -1, 1), 10),
        ((5, 0, -1), 10),
        ((0, 0, 1), 10),
        ((None, None, None), 10),
        ([None, 5], 10),
        ((False, 5, False), 10),
        ((E("x"), E("y"), 1), 10),
        (E("x"), 10),
        (E("Tuple(0, 5, 1)"), 10),
        ((0, 5, 1), None),
        ((1, 4, 1), E("x")),
        ((), 10),
        ((1,), 10),
        ((1, 2, 3, 4), 10),
    )
]
