"""Declared scalar vector method binding and missing protocols."""

CASES = [
    (name, args, kw)
    for name in ("Vector.angle_between",)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None], {"ignored": True}),
    )
]
