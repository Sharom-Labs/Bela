"""Borrowed source rotation on owned receivers and ordinary field values."""

from _native_case_types import OB

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for corners, array in (
    ([10, 20, 30], [2, 0, 1]),
    ([], []),
    ([1, 2], [0]),
    ([1], [4]),
    ([1, 2], [-1, 0]),
):
    perm = OB(CLASS, array_form=array)
    receiver = OB(CLASS, corners=corners, pgroup=[perm])
    CASES.append(("Polyhedron.rotate", [receiver, 0], {}))
for value in (None, 1, []):
    CASES.append(("Polyhedron.rotate", [value, 0], {}))
