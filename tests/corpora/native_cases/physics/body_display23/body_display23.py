"""Unbound source display errors and raw attribute dispatch."""

from _native_case_types import T

CASES = [
    (f"BodyBase.{method}", [receiver], {})
    for method in ("__str__", "__repr__")
    for receiver in (None, 42, True, T("text"), [], {}, (1,))
]
CASES += [
    (f"BodyBase.{method}", args, kwargs)
    for method in ("__str__", "__repr__")
    for args, kwargs in (([], {}), ([None, 1], {}), ([None], {"unexpected": 1}))
]
