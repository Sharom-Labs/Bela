"""Borrowed source failures; valid finite/infinite C callbacks have a state test."""

from _native_case_types import OB, E

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for receiver in (
    None,
    1,
    [],
    OB(CLASS, image=1),
    OB(CLASS, image=E("Lambda((), 0)")),
    OB(CLASS, image=E("Lambda((), oo)")),
):
    CASES.append(("GroupHomomorphism.is_surjective", [receiver], {}))
