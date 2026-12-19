"""Binding/error cases; real independent sphere math has Python and C clients."""

CASES = [
    (name, args, kw)
    for name in (
        "WrappingSphere.geodesic_length",
        "WrappingSphere.geodesic_end_vectors",
    )
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None, None], {}),
        ([None, None, None, None], {}),
        ([None, None, None], {"unexpected": True}),
    )
]
