"""Binding and missing cable state for load/tension operations."""

CASES = [
    (name, args, kw)
    for name, cases in (
        (
            "Cable.apply_load",
            (([], {}), ([None], {}), ([None, -1, None], {}), ([None, 0, (), 1], {})),
        ),
        (
            "Cable.tension_at",
            (([], {}), ([None], {}), ([None, 1], {}), ([None], {"bad": 1})),
        ),
    )
    for args, kw in cases
]
