"""Multiplier binding and missing-state cases; real solves have independent clients."""

CASES = [
    ("LagrangesMethod.solve_multipliers", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None, "dict", None], {}),
        ([None], {"unknown": True}),
    )
]
