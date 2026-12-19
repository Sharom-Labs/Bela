"""Parent inequality for intrinsic mathematical ring definitions."""

from _native_case_types import RG, D

CASES = []
for domain in ("ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"):
    parent = RG(domain + "[x]")
    for other in (parent, RG("ZZ[y]"), RG("QQ[x]"), D(domain), None):
        CASES.append(("PolyRing.__ne__", [parent, other], {}))
