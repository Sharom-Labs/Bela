"""Declared control evaluation methods: binding and missing receiver state."""

CASES = [
    (name + ".doit", args, kw)
    for name in ("Feedback", "MIMOParallel")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1, 2, 3], {}),
        ([None], {"ignored": True}),
    )
]
