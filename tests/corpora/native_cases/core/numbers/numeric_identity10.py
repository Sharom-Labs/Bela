"""The named ComplexInfinity contracts return any receiver unchanged."""

from _native_case_types import E, T

CASES = [
    ("ComplexInfinity." + method, [receiver], {})
    for method in ["floor", "ceiling"]
    for receiver in [E("zoo"), None, False, 2, T("x"), [1, 2], E("Rational(1, 2)")]
]
