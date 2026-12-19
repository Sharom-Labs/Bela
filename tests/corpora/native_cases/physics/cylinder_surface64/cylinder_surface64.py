"""Source binding cases; independent C/Python clients exercise real projection."""

CASES = [
    ("WrappingCylinder.point_on_surface", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None, None], {"unexpected": True}),
    )
]
