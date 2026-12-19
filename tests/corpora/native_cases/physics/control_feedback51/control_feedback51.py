"""MIMO feedback's ordinary Python binding and missing receiver state."""

CASES = [
    ("MIMOFeedback.doit", args, kwargs)
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, 1, 2, 3], {}),
        ([None], {"ignored": True}),
    )
]
