"""Public unconditioned Wild pattern constructor."""

from _native_case_types import E

CASES = [
    ("heaviside_pattern", [E("x")], {}),
    ("heaviside_pattern", [E("x+y")], {}),
    ("heaviside_pattern", [E("2")], {}),
]
