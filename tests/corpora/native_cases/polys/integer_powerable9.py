"""Unbound mixin methods, using the same integer operands in C and Python."""

from _native_case_types import OB

BASE = OB("sympy.polys.polyutils.IntegerPowerable")
CASES = [
    ("IntegerPowerable.__pow__", [2, e], {"modulo": mod})
    for e in (2, 3, 10, 1000)
    for mod in (None, 7)
]
CASES += [("IntegerPowerable.__pow__", [BASE, e], {}) for e in (-1, 0, 1)]
CASES += [
    ("IntegerPowerable._first_power", [BASE], {}),
    ("IntegerPowerable._zeroth_power", [BASE], {}),
    ("IntegerPowerable._negative_power", [BASE, -1], {}),
]
