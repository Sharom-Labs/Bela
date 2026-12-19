"""Puiseux parent coercion, fractional term views and calculus."""

from _native_case_types import DP, UP, UR, C, D, T, X

CASES = []
for domain in ("ZZ", "QQ", "GF(7)"):
    ring = UR(domain, "x", "y")
    half, negative = X("QQ", "1/2"), X("QQ", "-1/3")
    values = [
        {},
        {(0, 0): 1},
        {(half, 0): 2, (0, negative): -3},
        {(2, 1): 3, (0, 0): 1},
    ]
    for terms in values:
        p = UP(ring, terms)
        CASES.append(("PuiseuxRing.from_dict", [ring, terms], {}))
        CASES.append(("PuiseuxPoly.from_dict", [C("PuiseuxPoly"), terms, ring], {}))
        for name in (
            "monoms",
            "terms",
            "to_dict",
            "itermonoms",
            "iterterms",
            "as_expr",
        ):
            CASES.append(("PuiseuxPoly." + name, [p], {}))
        for x in (UP(ring, {(1, 0): 1}), UP(ring, {(0, 1): 1})):
            CASES.append(("PuiseuxPoly.diff", [p, x], {}))
    for n in (-3, 0, 5, 2**80):
        CASES.append(("PuiseuxRing.from_int", [ring, n], {}))
        CASES.append(("PuiseuxRing.ground_new", [ring, n], {}))
        CASES.append(("PuiseuxRing.domain_new", [ring, n], {}))
    CASES.append(
        ("PuiseuxRing.from_poly", [ring, X(DP(domain, "x", "y"), "x**2 + y")], {})
    )
    for x in (UP(ring, {(1, 0): 1}), UP(ring, {(0, 1): 1}), UP(ring, {(0, 0): 1})):
        CASES.append(("PuiseuxRing.index", [ring, x], {}))
CASES.append(("PuiseuxRing", [T("x,y"), D("QQ")], {}))

# Multiply or divide the coefficient by the rational exponent before ZZ
# conversion; reject genuinely nonintegral resulting coefficients.
r = UR("ZZ", "x")
x = UP(r, {(1,): 1})
for coefficient in (1, 2, 3):
    p = UP(r, {(X("QQ", "1/2"),): coefficient})
    CASES.append(("PuiseuxPoly.diff", [p, x], {}))
