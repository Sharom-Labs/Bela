"""Vector Point display lookup and binding errors on arbitrary receivers."""

from _native_case_types import T

CASES = [
    ("Point.__str__", [receiver], {})
    for receiver in (None, 42, True, T("N"), [], {}, (1,))
]
CASES += [
    ("Point.__str__", args, kwargs)
    for args, kwargs in (([], {}), ([None, 1], {}), ([None], {"unexpected": 1}))
]
