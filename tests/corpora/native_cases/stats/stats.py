"""Reviewed shared-API cases: stats."""

from _native_case_types import (
    E,
    R,
    T,
)

CASES = [
    # Round 9B: the stats entry points.
    ("probability", [R("Normal('X', 0, 1) > 0")], {}),
    ("probability", [R("Normal('X', 0, 1) > 1")], {"evaluate": False}),
    ("probability", [R("Die('D', 6) > 3")], {}),
    ("probability", [R("Die('D', 6) > 3"), R("Die('D', 6) < 6")], {}),
    ("probability", [R("Normal('Y', 3, 2) < 3")], {}),
    ("probability", [E("x > 0")], {}),
    ("expectation", [R("Normal('X', 0, 1)**2")], {}),
    ("expectation", [R("2*Normal('Y', 3, 2) + 1")], {}),
    ("expectation", [R("Die('D', 6)")], {}),
    ("expectation", [R("Die('D', 6)"), R("Die('D', 6) > 3")], {}),
    ("expectation", [R("Normal('X', 0, 1)")], {"evaluate": False}),
    ("expectation", [E("x + 1")], {}),
    ("expectation", [3], {}),
    ("density", [R("Normal('X', 0, 1)")], {}),
    ("density", [R("Die('D', 6)")], {}),
    ("density", [R("2*Die('D', 6)")], {}),
    ("density", [R("Die('D', 6)"), R("Die('D', 6) > 3")], {}),
    ("density", [R("Normal('X', 0, 1)")], {"evaluate": False}),
    ("variance", [R("Normal('X', 0, 1)")], {}),
    ("variance", [R("2*Normal('Y', 3, 2)")], {}),
    ("variance", [R("Die('D', 6)")], {}),
    ("variance", [R("Normal('X', 0, 1)"), R("Normal('X', 0, 1) > 0")], {}),
    ("Normal", [T("X"), 0, 1], {}),
    ("Normal", [T("Z"), E("mu"), E("sigma")], {}),
    ("Normal", [E("y"), 1, 2], {}),
    ("Normal", [T("X"), 0, -1], {}),
    ("Normal", [3, 0, 1], {}),
]


from _native_case_types import ST

from _native_cases_data.stats.stats_constructors import SAMPLES

CASES.extend(("density", [ST(name, T("X"), *args)], {}) for name, args in SAMPLES)
