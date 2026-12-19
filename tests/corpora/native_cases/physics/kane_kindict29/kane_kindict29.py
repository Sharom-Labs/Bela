"""Kane mapping accessor lookup and argument-binding errors."""

from _native_case_types import T

CASES = [
    ("KanesMethod.kindiffdict", [value], {})
    for value in (None, 42, True, T("N"), [], {}, (1,))
]
CASES += [
    ("KanesMethod.kindiffdict", args, kwargs)
    for args, kwargs in (([], {}), ([None, 1], {}), ([None], {"unexpected": 1}))
]
