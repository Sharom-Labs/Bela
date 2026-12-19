"""Raw symmetric finite-field conversion: no coefficient narrowing."""

from _native_case_types import E, T

CASES = []
for a in (0, 2, 5, -3, 2.5, E("2**100"), E("1/3")):
    for p in (7, -7, 0, 2.5, -5e-324, E("2**100+1"), E("3/2")):
        CASES.append(("gf_int", [a, p], {}))
for p in (None, T("2"), [2]):
    CASES.append(("gf_int", [1, p], {}))
for f in ([], [0, 2, 5], (0, 2, 5), [True, False, 8], [E("2**100"), E("1/3")]):
    for p in (7, -7, 0, 2.5, E("3/2")):
        CASES.append(("gf_to_int_poly", [f, p], {}))
        CASES.append(("gf_to_int_poly", [f, p], {"symmetric": False}))
CASES.append(("gf_to_int_poly", [None, None], {"symmetric": False}))
