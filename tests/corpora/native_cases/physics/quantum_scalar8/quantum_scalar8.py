"""Portable search, splice and continued-fraction helper cases."""

from _native_case_types import E, T

CASES = []
for circuit, sub in [
    ((1, 2, 3, 2, 3), (2, 3)),
    ((1, 2), (3,)),
    ((), ()),
    ((1,), ()),
    ((1,), (1, 2)),
]:
    for start, end in [(0, 0), (1, 0), (2, 2), (-1, 0), (0, 99)]:
        # Large bounds may raise at an actual out-of-range read, as in SymPy.
        CASES.append(("find_subcircuit", [circuit, sub], {"start": start, "end": end}))
    for replacement in [None, (), (9,), (E("x"), E("y"))]:
        CASES.append(("replace_subcircuit", [circuit, sub], {"replace": replacement}))
for circuit, sub in [(T("abcabc"), T("bc")), (T("aaaaab"), T("aab"))]:
    CASES.append(("find_subcircuit", [circuit, sub], {}))
    CASES.append(("replace_subcircuit", [circuit, sub], {"replace": T("!")}))
for values, limit in [
    ([1], 3),
    ([1, 2, 3], 5),
    ([1, 20, 3], 5),
    ([20, 1], 5),
    ([], 3),
    ([E("1/2"), E("2/3")], 5),
    ((1.5, 2.0), 5),
    ([True], 2),
]:
    CASES.append(("ratioize", [values, limit], {}))

for x, y, n in [
    (12, 17, 5),
    (-12, 17, 5),
    (12, -17, 5),
    (5, 0, 3),
    (0, 1, 0),
    (2**160 + 17, 2**159 + 3, 2**200),
]:
    CASES.append(("getr", [x, y, n], {}))
