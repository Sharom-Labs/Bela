"""Binding and missing-state cases for Arch removal."""

CASES = [
    ("Arch.remove_load", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, "P"], {}),
        ([None, "P", 1], {}),
        ([None], {"bad": 1}),
    )
]
CASES.extend(
    ("Arch.apply_load", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 0, "P", 1, 2], {}),
        ([None, 0, "P", 1, 2, None, None, 3], {}),
        ([None], {"bad": 1}),
    )
)
