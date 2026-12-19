"""Shared binding and missing-state cases; verified bugs have pinned tests."""

CASES = [
    (name, args, kw)
    for name, cases in (
        (
            "Cable.apply_length",
            (
                ([], {}),
                ([None], {}),
                ([None, 1], {}),
                ([None, 1, 2], {}),
                ([None], {"bad": 1}),
            ),
        ),
        (
            "Cable.remove_loads",
            (([], {}), ([None], {}), ([None, "P"], {}), ([None], {"bad": 1})),
        ),
    )
    for args, kw in cases
]
