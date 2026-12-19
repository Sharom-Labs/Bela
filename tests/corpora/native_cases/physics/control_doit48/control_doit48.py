"""Declared-method binding cases for SISO connection evaluation."""

CASES = [
    (name + ".doit", args, kw)
    for name in ("Series", "Parallel")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([], {"bad": 1}),
        ([None], {"ignored": True}),
    )
]
