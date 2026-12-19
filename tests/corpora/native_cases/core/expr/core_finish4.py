"""Exact numeric comparisons and nested-container checks."""

from _native_case_types import E

CASES = [
    ("equal_valued", [E("0.5"), E("Rational(1,2)")], {}),
    ("equal_valued", [E("0.1"), E("Rational(1,10)")], {}),
    ("equal_valued", [E("0.5000000000000000000000000000000000000000"), E("0.5")], {}),
    ("equal_valued", [E("-2.0"), -2], {}),
    ("equal_valued", [E("x"), E("x")], {}),
    ("equal_valued", [E("x"), E("y")], {}),
    ("equal_valued", [E("oo"), E("oo")], {}),
    ("all_close", [[1, 2], [1, 2]], {}),
    ("all_close", [[1, 2], [1]], {}),
    ("all_close", [[[1], (2,)], [[1], (2,)]], {}),
    ("all_close", [E("x + 0.5"), E("x + 1/2")], {}),
    ("all_close", [E("1.001"), 1], {"rtol": 0.01}),
    ("all_close", [E("1.001"), 1], {"rtol": 0, "atol": 0}),
]
