"""Weyl matrices on canonical owners and genuinely replaced Cartan children."""

from _native_case_types import OB, T

KEY = "sympy.liealgebras.weyl_group.WeylGroup"
CASES = []
for kind in ("A3", "B3", "C3", "D4", "E6", "E7", "E8", "F4", "G2"):
    # E's r1 is independently tested against the defining simple root, not
    # against SymPy's nonorthogonal transcription (verified upstream bug 26).
    words = ("", "r2", "r2*r3", "r0", "r9", "rx", "r9*rx")
    if not kind.startswith("E"):
        words += ("r1", "r1*r2", "r1*rx")
    for word in words:
        CASES.append(("WeylGroup.matrix_form", [OB(KEY, T(kind)), T(word)], {}))
for family in ("B", "C", "F", "G", "Z"):
    child = OB("sympy.liealgebras.type_a.TypeA", 3, series=T(family))
    CASES.append(
        ("WeylGroup.matrix_form", [OB(KEY, T("A3"), cartan_type=child), T("r2")], {})
    )
for word in (None, 1, [T("r"), T("2")]):
    CASES.append(("WeylGroup.matrix_form", [OB(KEY, T("A3")), word], {}))
for rank in (6, 7, 8):
    for word in ("r1", "r1*r1"):
        CASES.append(("WeylGroup.matrix_form", [OB(KEY, T(f"E{rank}")), T(word)], {}))
for kind in ("A3", "B3", "D4", "E6", "F4", "G2"):
    for index in (10**100, -(10**100), -(2**63)):
        CASES.append(("WeylGroup.matrix_form", [OB(KEY, T(kind)), [T("r"), index]], {}))
