"""Quotient construction accepts base-ring elements, unlike convert()."""

from _native_case_types import AD, X

_base = AD("QQ", "x")
_quotient = AD("QQ", "x", ideal=["x**2 + 1"])
CASES = [
    ("QuotientRing.__call__", [_quotient, X(_base, "x**2")], {}),
    ("QuotientRing.new", [_quotient, X(_base, "x**2")], {}),
]
