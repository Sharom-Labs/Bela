"""Rational-function orders without differential-extension state."""

from _native_case_types import E, P

CASES = [
    ("order_at", [P("(x-1)**3*(x+1)"), P("x-1"), E("x")], {}),
    ("order_at", [P("x**2+1"), P("x-1"), E("x")], {}),
    ("order_at_oo", [P("x**3+1"), P("x**2+1"), E("x")], {}),
    ("order_at_oo", [P("x+1"), P("x**3+1"), E("x")], {}),
]
