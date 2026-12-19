"""Kane RHS binding and missing state; independent clients cover actual solves."""

CASES = [
    ("KanesMethod.rhs", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None, None], {}),
        ([None], {"unknown": True}),
    )
]
