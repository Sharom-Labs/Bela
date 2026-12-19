"""Ring construction and denominator clearing through source protocols."""

from _native_case_types import DP, RG, D, X

CASES = []
for domain in ("ZZ", "QQ", "QQ<sqrt(2)>"):
    ring = RG(domain + "[x,y]")
    for coefficient in (0, 3, X("QQ", "1/2")):
        CASES.append(("PolyRing.term_new", [ring, (2, 1), coefficient], {}))
    for pairs in ([], [((1, 0), 3), ((0, 1), 0)], [((1, 0), 2), ((1, 0), 4)]):
        CASES.append(("PolyRing.from_terms", [ring, pairs], {}))
        CASES.append(("PolyRing.from_dict", [ring, dict(pairs)], {}))
    CASES.append(("PolyRing.from_dict", [ring, {(1, 0): 2}, D("ZZ")], {}))
for domain, formula in (
    ("ZZ", "x+1"),
    ("QQ", "x/2+y/3+1/6"),
    ("QQ", "0"),
    ("QQ<sqrt(2)>", "sqrt(2)*x + 1"),
):
    CASES.append(("PolyElement.clear_denoms", [X(DP(domain, "x", "y"), formula)], {}))
