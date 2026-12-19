"""Sparse cofactor helper results across the shared table's adapters."""
from _native_case_types import X

CASES = []
for domain in ("ZZ[x]", "QQ[x]"):
    CASES.extend([
        ("PolyElement._gcd_zero", [X(domain, "0"), X(domain, "x+1")], {}),
        ("PolyElement._gcd_zero", [X(domain, "0"), X(domain, "-x-1")], {}),
        ("PolyElement._gcd_monom", [X(domain, "2*x**2"), X(domain, "4*x**3+6*x**2")], {}),
        ("PolyElement._gcd", [X(domain, "x**2-1"), X(domain, "x**2+2*x+1")], {}),
    ])
CASES.extend([
    ("PolyElement._gcd_QQ", [X("QQ[x]", "x**2-1"), X("QQ[x]", "x**2+2*x+1")], {}),
    ("PolyElement._gcd_ZZ", [X("ZZ[x]", "x**2-1"), X("ZZ[x]", "x**2+2*x+1")], {}),
])
