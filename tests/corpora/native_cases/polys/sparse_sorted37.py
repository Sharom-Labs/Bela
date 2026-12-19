"""Ordering protocols over actual mathematical inputs and structural receivers."""

from _native_case_types import AD, AM, OB, D, T, X

CASES = []
seq = [((1, 0), 5), ((0, 2), 7), ((2, 0), 11)]
for order in [None, T("lex"), T("grlex"), T("grevlex"), T("ilex"), T("invalid"), 1]:
    CASES.append(("PolyElement._sorted", [X("ZZ[x,y]", "x+y"), seq, order], {}))
module = AM(AD("QQ", "x"), 1)
receiver = OB(
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism",
    module,
    module,
    domain=D("ZZ"),
    ngens=0,
)
CASES.append(("PolyRing._gens", [receiver], {}))
