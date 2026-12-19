"""Sparse algorithms share the engine parent records across adapters."""

from _native_case_types import DP, X

CASES = []
for domain in ("ZZ[x]", "QQ[x]", DP("GF(7)", "x"), "ZZ[x,y]"):
    for left, right in (("x**2-1", "x-1"), ("0", "x+1"), ("x+1", "0")):
        for name in ("gcd", "lcm", "cofactors", "cancel"):
            CASES.append(
                ("PolyElement." + name, [X(domain, left), X(domain, right)], {})
            )

for domain in ("QQ[x]", "ZZ[x,y]"):
    for name in ("div", "rem", "quo", "exquo"):
        CASES.append(
            ("PolyElement." + name, [X(domain, "x**2-1"), X(domain, "x-1")], {})
        )
    for name in ("div", "rem", "quo"):
        CASES.append(
            (
                "PolyElement." + name,
                [X(domain, "x**2+1"), [X(domain, "x-1"), X(domain, "x+1")]],
                {},
            )
        )
