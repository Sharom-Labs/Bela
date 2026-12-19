"""Continued-fraction stopping uses numeric operators without coercion."""

from _native_case_types import E

CASES = [
    ("rationalize", [x], {})
    for x in [
        0,
        3,
        0.333333333333333,
        3.141592653589793,
        E("22/7"),
        E("-22/7"),
        E("1.414213562373095"),
    ]
]
CASES += [
    ("rationalize", [3.141592653589793, limit], {}) for limit in [0, 2, 10, 100, 10000]
]
