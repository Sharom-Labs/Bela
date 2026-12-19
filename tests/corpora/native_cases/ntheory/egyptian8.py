"""Egyptian fraction algorithms (``sympy.ntheory.egyptian_fraction``)."""

from _native_case_types import E

CASES = []
for name in ("egypt_greedy", "egypt_graham_jewett", "egypt_takenouchi", "egypt_golomb"):
    for x, y in ((1, 7), (3, 7), (4, 13), (5, 121), (2, 3), (7, 15), (E("3"), E("11"))):
        CASES.append((name, [x, y], {}))
for r in ("Rational(5, 2)", "Rational(3, 4)", "Integer(2)", "Rational(1, 7)"):
    CASES.append(("egypt_harmonic", [E(r)], {}))
