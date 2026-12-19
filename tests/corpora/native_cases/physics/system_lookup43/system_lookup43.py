"""Binding and missing state for System name lookups."""

CASES = [
    (name, args, kw)
    for name in ("System.get_body", "System.get_joint")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, "x"], {}),
        ([None, "x", 1], {}),
        ([None], {"bad": 1}),
    )
]
