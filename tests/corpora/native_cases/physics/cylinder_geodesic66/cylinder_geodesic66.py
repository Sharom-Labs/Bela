"""Binding/error cases; real C and Python geometry clients cover actual math."""

CASES = [
    ("WrappingCylinder.geodesic_length", args, kwargs)
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None, None, None, None], {}),
        ([None, None, None], {"unexpected": True}),
    )
]
