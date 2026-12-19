"""Finite-extension source fields through generic owners and dense values."""

from _native_case_types import AD, DMPV, OB, D, E

IDEAL = "sympy.polys.agca.ideals.Ideal"
CASES = []
for domain in ("ZZ", "QQ"):
    owner = OB(IDEAL, D("ZZ"), ring=AD(domain, "x"))
    for rep in ([], [3], [1, 2], [1, 0, -2]):
        element = OB(IDEAL, D("ZZ"), rep=DMPV(rep, domain))
        CASES.append(("MonogenicFiniteExtension.to_sympy", [owner, element], {}))
        CASES.append(("ExtensionElement.to_ground", [element], {}))
    CASES.append(("ExtensionElement.parent", [OB(IDEAL, D("ZZ"), ext=D(domain))], {}))
for domain, value in (("ZZ", "3"), ("QQ", "1/3"), ("GF(7)", "-3")):
    CASES.append(("MonogenicFiniteExtension.from_sympy", [D(domain), E(value)], {}))
for method in ("parent", "to_ground"):
    CASES.append(("ExtensionElement." + method, [None], {}))
