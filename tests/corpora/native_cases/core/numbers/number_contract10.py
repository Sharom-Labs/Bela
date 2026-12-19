"""Unbound Number contracts do not dispatch to concrete rounding overrides."""

from _native_case_types import E, T

CASES = [
    ("Number." + method, [receiver], {})
    for method in ["floor", "ceiling"]
    for receiver in [None, 1, False, [], T("x"), E("Rational(1, 2)"), E("Float('1.5')")]
]
