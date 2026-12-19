"""Reset's borrowed Basic-body semantics on existing owned class instances."""

from _native_case_types import OB, E, T

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for corner in (E("Tuple(0, 1, 2)"), E("FiniteSet(1, 2)"), T("corners"), (0, 1, 2)):
    CASES.append(("Polyhedron.reset", [OB(CLASS, corner)], {}))
CASES.append(("Polyhedron.reset", [OB(CLASS)], {}))
for value in (None, 1, []):
    CASES.append(("Polyhedron.reset", [value], {}))
