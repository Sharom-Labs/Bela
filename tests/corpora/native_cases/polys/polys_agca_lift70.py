"""Quotient-ring module lift/unlift on real and ordinary field owners."""

from _native_case_types import AD, AE, AM, OB, ST, D, E

CASES = []
for order in ("lex", "grevlex", "ilex"):
    ring = AD("QQ", "x", order=order, ideal=["x**2+1"])
    module = AM(ring, 2)
    for row in ([1, 0], [E("x"), E("x+1")], [0, 0]):
        element = AE(module, row)
        lifted = ST("FreeModuleQuotientRing.lift", module, element)
        CASES.append(("FreeModuleQuotientRing.lift", [module, element], {}))
        CASES.append(("FreeModuleQuotientRing.unlift", [module, lifted], {}))
    CASES.append(("FreeModuleQuotientRing.lift", [module, [1, 0]], {}))

IDEAL = "sympy.polys.agca.ideals.Ideal"
free = AM(AD("QQ", "x"), 2)
owner = OB(IDEAL, D("ZZ"), quot=free)
values = [OB(IDEAL, D("ZZ"), data=E("x")), OB(IDEAL, D("ZZ"), data=1)]
CASES.append(("FreeModuleQuotientRing.lift", [owner, values], {}))
CASES.append(
    ("FreeModuleQuotientRing.unlift", [free, OB(IDEAL, D("ZZ"), data=[1, 0])], {})
)
