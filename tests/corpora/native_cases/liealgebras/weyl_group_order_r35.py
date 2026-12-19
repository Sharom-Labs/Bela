"""Finite Weyl orders and live Cartan-child exception/series branches."""

from _native_case_types import OB, T

KEY = "sympy.liealgebras.weyl_group.WeylGroup"
CASES = []
for kind in ("A1", "A3", "B3", "C3", "D4", "E5", "E6", "E7", "E8", "F4", "G2"):
    CASES.append(("WeylGroup.group_order", [OB(KEY, T(kind))], {}))
for child in (None, 1):
    CASES.append(("WeylGroup.group_order", [OB(KEY, T("A3"), cartan_type=child)], {}))
for family in ("A", "B", "C", "D", "E", "F", "G", "Z"):
    child = OB("sympy.liealgebras.type_a.TypeA", 3, series=T(family))
    CASES.append(("WeylGroup.group_order", [OB(KEY, T("A3"), cartan_type=child)], {}))
