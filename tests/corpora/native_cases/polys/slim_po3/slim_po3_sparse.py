"""Reviewed variadic deflation cases, including zero and invalid carriers."""

from _native_case_types import X

CASES = []
for domain in ("ZZ[x]", "QQ[x]", "ZZ[x,y]"):
    for polys in (
        ("0",),
        ("x**6+1",),
        ("x**6+1", "x**9"),
        ("x**6+1", "x**9", "x**15"),
        ("0", "0"),
    ):
        CASES.append(("PolyElement.deflate", [X(domain, p) for p in polys], {}))
for invalid in (3, [], "x"):
    CASES.append(("PolyElement.deflate", [X("ZZ[x]", "x"), invalid], {}))

for domain, polynomial, multipliers in (
    ("ZZ[x]", "x**2+1", [3]),
    ("QQ[x]", "x**3+x", [0]),
    ("ZZ[x,y]", "x**2+y**3", [2, 3]),
    ("ZZ[x]", "0", [2]),
    ("ZZ[x]", "x", [-1]),
    ("ZZ[x]", "x", [1.0]),
    ("ZZ[x]", "x", [2**70]),
    ("ZZ[x]", "x", None),
    ("ZZ[x]", "x", "2"),
):
    CASES.append(("PolyElement.inflate", [X(domain, polynomial), multipliers], {}))

for domain in ("ZZ[x]", "QQ[x]"):
    for monomial in ((0,), (1,), (4,)):
        CASES.append(("PolyElement.mul_monom", [X(domain, "2*x**3+6*x+1"), monomial], {}))
        for coefficient in (0, 2):
            CASES.append(("PolyElement.quo_term", [X(domain, "2*x**3+6*x+1"), (monomial, coefficient)], {}))
