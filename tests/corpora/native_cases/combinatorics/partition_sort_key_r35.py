"""Borrowed Partition.sort_key on ordinary owned field-bearing receivers."""

from _native_case_types import OB, E, T

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for members in ((), (3, 1, 2), (E("x"), E("y")), (T("b"), T("a"))):
    for order in (None, T("lex"), T("grlex")):
        receiver = OB(CLASS, members=members, size=len(members), rank=0)
        CASES.append(("Partition.sort_key", [receiver, order], {}))
for receiver in (None, 1, []):
    CASES.append(("Partition.sort_key", [receiver], {}))
