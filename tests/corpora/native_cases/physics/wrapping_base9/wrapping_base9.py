"""Unbound abstract bodies and representation with portable primitive receivers."""

from _native_case_types import T

CASES = [
    (f"WrappingGeometryBase.{method}", [receiver, *args], {})
    for method, args in (
        ("point_on_surface", [None]),
        ("geodesic_length", [None, [1]]),
        ("geodesic_end_vectors", [None, [1]]),
        ("__repr__", []),
    )
    for receiver in (None, 42, True, T("text"), [], {}, (1,))
]
