"""Sphere method binding; real geometry/math has independent Python/C clients."""

CASES = [
    ("WrappingSphere.point_on_surface", args, kw)
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None, None], {"unexpected": True}),
    )
]
