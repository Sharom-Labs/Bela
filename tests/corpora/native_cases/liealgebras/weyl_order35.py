"""Canonical Weyl owners, exact finite orders and reviewed G2 identities."""

from _native_case_types import OB, T

KEY = "sympy.liealgebras.weyl_group.WeylGroup"
CASES = []
for kind in ("A3", "B3", "C3", "D4", "E6", "E7", "E8", "F4"):
    words = ("", "r2", "r2*r3")
    if not kind.startswith("E"):
        words += ("r1", "r1*r1", "r1*r2")
    CASES += [
        ("WeylGroup.element_order", [OB(KEY, T(kind)), T(word)], {}) for word in words
    ]
for word in ("", "r1", "r2", "r1*r2", "r1*r1", "r2*r2", "r1*r2*r2*r1", "r1*r1*r2*r2"):
    CASES.append(("WeylGroup.element_order", [OB(KEY, T("G2")), T(word)], {}))
CASES.append(("WeylGroup.element_order", [OB(KEY, T("B4")), T("r1*r4*r2")], {}))
for word in ("r1*r1*r2*r1", "r1*r1*r2*r1*r2*r1"):
    CASES.append(("WeylGroup.element_order", [OB(KEY, T("G2")), T(word)], {}))
