"""Binding and missing receiver behavior for Feedback expression conversion."""

CASES = [
    ("Feedback.to_expr", args, kw)
    for args, kw in (([], {}), ([None], {}), ([None, 1], {}), ([], {"bad": 1}))
]
