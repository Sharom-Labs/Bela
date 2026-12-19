"""Binding and missing source state for Arch member placement."""

CASES = [
    ("Arch.add_member", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([None, 1, 2], {}),
        ([None], {"bad": 1}),
    )
]
