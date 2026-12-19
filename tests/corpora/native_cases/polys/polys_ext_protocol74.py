"""Extension-element read protocols on general field owners."""

from _native_case_types import OB, D, E

IDEAL = "sympy.polys.agca.ideals.Ideal"
CASES = []
for value in (None, 0, 2, [], [1], E("x")):
    CASES.append(("ExtensionElement.__bool__", [OB(IDEAL, D("ZZ"), rep=value)], {}))
for value in (None, 0, 2, [1, 2], E("x")):
    CASES.append(("ExtensionElement.__pos__", [value], {}))
for value in (None, 0, [], E("x")):
    CASES.append(("ExtensionElement.__eq__", [None, value], {}))
for left, right in ((None, None), (1, 1), (1, 2), ([1], [1]), ([1], [])):
    CASES.append(("ExtensionElement.__ne__", [left, right], {}))
for name in ("__str__", "__repr__"):
    for expression in ("x", "x**2 + 1", "Rational(2,3)"):
        owner = OB(IDEAL, D("ZZ"), as_expr=E(f"Lambda((),{expression})"))
        CASES.append((f"ExtensionElement.{name}", [owner], {}))
for value in (None, 0, [1], E("x")):
    parent = OB(IDEAL, D("ZZ"), convert=E("Lambda(x,x)"))
    owner = OB(IDEAL, D("ZZ"), ext=parent)
    argument = OB(IDEAL, D("ZZ"), rep=value)
    CASES.append(("ExtensionElement._get_rep", [owner, argument], {}))
CASES.append(("ExtensionElement.__bool__", [None], {}))
