"""Copies preserve parent and coefficients without normalization."""

from _native_case_types import X

CASES = [
    ("PolyElement.copy", [X(domain, expression)], {})
    for domain in ("ZZ[x,y]", "QQ[x,y]", "RR[x,y]")
    for expression in ("0", "1", "x+y", "x**3+2*y")
] + [
    ("FracElement.copy", [X(domain, expression)], {})
    for domain in ("ZZ(x,y)", "QQ(x,y)")
    for expression in ("0", "1", "x/(y+1)", "x**3+2*y")
]
