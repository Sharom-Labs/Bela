"""Primitive elements: primitive polynomial, combination and inverse representations."""

from _native_case_types import E

CASES = []
for extensions in (
    [E("sqrt(2)")],
    [E("sqrt(2)"), E("sqrt(3)")],
    [E("sqrt(2)"), E("-sqrt(2)")],
    [E("sqrt(2)"), 3],
    [2, 3],
    [E("I"), E("sqrt(2)")],
    [],
):
    for x in (None, E("t")):
        for ex in (False, True):
            for polys in (False, True):
                CASES.append(
                    ("primitive_element", [extensions, x], {"ex": ex, "polys": polys})
                )

from _native_case_types import T

for bad in (2, 0, E("sqrt(2)"), [T("sqrt(2)")], T("sqrt(2)")):
    CASES.append(("primitive_element", [bad], {}))
