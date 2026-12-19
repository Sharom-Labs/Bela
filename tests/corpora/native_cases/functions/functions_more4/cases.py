"""Integer-like numeric conversion helper."""

from _native_case_types import E, T

CASES = [
    ("intlike", [E("nan")], {}),
    ("intlike", [T("x")], {}),
    ("intlike", [3], {}),
    ("intlike", [3.0], {}),
    ("intlike", [3.5], {}),
    ("intlike", [E("pi")], {}),
    ("intlike", [T("3")], {}),
    ("intlike", [None], {}),
]
