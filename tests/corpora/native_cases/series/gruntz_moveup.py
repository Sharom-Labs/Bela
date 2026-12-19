"""Structural Gruntz substitution, not a mutable SubsSet operation."""

from _native_case_types import E

CASES = [
    ("moveup", [[E("x"), E("log(x)"), E("x+y")], E("x")], {}),
    ("moveup", [(E("x"), E("exp(x)")), E("x")], {}),
    ("moveup", [[], E("x")], {}),
    ("moveup", [[1], E("x")], {}),
]
