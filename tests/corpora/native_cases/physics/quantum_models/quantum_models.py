"""Oscillator and ring models retain a genuine native HBar singleton class."""

from _native_case_types import E

CASES = [
    ("energy", [0, E("m"), E("r")], {}),
    ("energy", [2, E("m"), E("r")], {}),
    ("energy", [1, 2, 3], {}),
]
