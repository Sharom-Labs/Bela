"""Binding cases; real mechanics and standalone C exercise positive tangents."""

CASES = [
    ("WrappingCylinder.geodesic_end_vectors", [], {}),
    ("WrappingCylinder.geodesic_end_vectors", [None], {}),
    ("WrappingCylinder.geodesic_end_vectors", [None, None], {}),
    ("WrappingCylinder.geodesic_end_vectors", [None, None, None], {}),
    ("WrappingCylinder.geodesic_end_vectors", [None, None, None, None], {}),
    ("WrappingCylinder.geodesic_end_vectors", [None, None, None], {"unknown": True}),
]
