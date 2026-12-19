"""Shared binding/missing state for Arch support and crown changes."""

CASES = [
    (name, args, kw)
    for name in ("Arch.change_support_position", "Arch.change_crown_position")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1, 2, 3], {}),
        ([None], {"bad": 1}),
    )
]
