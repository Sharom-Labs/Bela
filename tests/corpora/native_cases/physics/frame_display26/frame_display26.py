"""Unbound ReferenceFrame display lookup and binding errors."""

from _native_case_types import T

CASES = [
    ("ReferenceFrame.__str__", [receiver], {})
    for receiver in (None, 42, True, T("N"), [], {}, (1,))
]
CASES += [
    ("ReferenceFrame.__str__", args, kwargs)
    for args, kwargs in (([], {}), ([None, 1], {}), ([None], {"unexpected": 1}))
]
