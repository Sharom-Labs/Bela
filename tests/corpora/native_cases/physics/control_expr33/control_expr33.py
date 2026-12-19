"""Plain-method binding and missing-state cases against live source bodies."""

CASES = [
    (name, args, kw)
    for name in ("Series.to_expr", "Parallel.to_expr")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([42], {}),
        ([[]], {}),
        ([None, 1], {}),
        ([None], {"unexpected": 1}),
    )
]
