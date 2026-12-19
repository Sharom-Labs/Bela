"""Borrowed unit-order predicates; successful callbacks have a C state test."""

from _native_case_types import OB, E

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for name, field in (("is_injective", "kernel"), ("is_trivial", "image")):
    for receiver in (None, 1, []):
        CASES.append((f"GroupHomomorphism.{name}", [receiver], {}))
    for value in ("0", "2", "x"):
        receiver = OB(CLASS, **{field: E(f"Lambda((), {value})")})
        CASES.append((f"GroupHomomorphism.{name}", [receiver], {}))
