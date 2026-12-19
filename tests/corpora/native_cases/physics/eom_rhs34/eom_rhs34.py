"""Binding and absent-state cases for RHS composition methods."""

CASES = [
    (name, args, kwargs)
    for name in ("LagrangesMethod.rhs", "JointsMethod.rhs")
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([42], {}),
        ([None, None, None], {}),
        ([None], {"unexpected": 1}),
    )
]
