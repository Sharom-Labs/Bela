"""Weyl names and diagrams over a general Basic owner and live Cartan child."""

from _native_case_types import OB, ST, T

KEY = "sympy.liealgebras.weyl_group.WeylGroup"
CASES = []
for method in ("group_name", "coxeter_diagram"):
    for data in (
        "A1",
        "A3",
        "B3",
        "C3",
        "D4",
        "E5",
        "E6",
        "E7",
        "E8",
        "F4",
        "G2",
    ):
        CASES.append(("WeylGroup." + method, [OB(KEY, T(data))], {}))
    for child in (None, 1):
        CASES.append(("WeylGroup." + method, [OB(KEY, T("A3"), cartan_type=child)], {}))
    for family in ("G", "F", "Z"):
        child = OB("sympy.liealgebras.type_a.TypeA", 3, series=T(family))
        CASES.append(("WeylGroup." + method, [OB(KEY, T("A3"), cartan_type=child)], {}))
for value in (T("A3"), [T("B"), 3], T("E5"), T("A-1"), T("B1"), None):
    cls = ST("_obj_class", OB(KEY, T("A3")))
    CASES.append(("WeylGroup.__new__", [cls, value], {}))
