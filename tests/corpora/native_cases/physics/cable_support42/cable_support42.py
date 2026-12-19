"""Cable support binding and missing-state cases."""

CASES = [
    ("Cable.change_support", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, "A", ()], {}),
        ([None, "A", (), 1], {}),
        ([None], {"bad": 1}),
    )
]
