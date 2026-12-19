"""Seeded finite-field draws and their IPolys receiver shape."""

from _native_case_types import RG, D, E

CASES = []
for domain in ("ZZ", "QQ", "GF(2)"):
    for degree in (0, 3):
        for polys in (False, True):
            CASES.append(
                (
                    "random_poly",
                    [E("x"), degree, -1, 1],
                    {"domain": D(domain), "polys": polys},
                )
            )
CASES.append(("random_poly", [E("x"), 3, -10, 10], {}))
for x, n, low, high in [
    (E("x"), -1, 1, 2),
    (E("x"), 2, 3, 2),
    (E("x"), 2, 0.5, 2),
    (2, 2, 1, 2),
]:
    CASES.append(("random_poly", [x, n, low, high], {}))
for p in (2, 5, 17):
    for degree in (1, 3, 5):
        for name in ("gf_random", "gf_irreducible"):
            CASES.append((name, [degree, p, D("ZZ")], {}))
            CASES.append(("IPolys." + name, [RG(f"GF({p})[x]"), degree], {}))
for degree in (-2, 0, 4):
    for p in (0, -5, 5):
        CASES.append(("gf_random", [degree, p, D("ZZ")], {}))
for degree in (-2, 0, 2.5):
    CASES.append(("IPolys.gf_random", [RG("GF(5)[x]"), degree], {}))
CASES.extend(
    [
        ("gf_random", [3, 5, D("QQ")], {}),
        ("gf_random", [3, 5.5, D("ZZ")], {}),
        ("IPolys.gf_random", [RG("QQ[x]"), 3], {}),
        ("IPolys.gf_irreducible", [RG("QQ[x]"), 3], {}),
    ]
)
