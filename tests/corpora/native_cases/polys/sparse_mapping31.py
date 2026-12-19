"""Source accessors on general dictionary-subclass owners."""

from _native_case_types import OB, RG, X

CASES = []
for domain, terms in [
    ("QQ[x]", {(3,): X("QQ", "1/2"), (0,): X("QQ", "-2/3")}),
    ("ZZ[x,y]", {(2, 1): 3, (0, 0): -1}),
    ("QQ[x]", {}),
]:
    owner = OB("sympy.polys.rings.PolyElement", RG(domain), terms)
    for method in ("to_dict", "listcoeffs", "listmonoms", "listterms"):
        CASES.append(("PolyElement." + method, [owner], {}))
