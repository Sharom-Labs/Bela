"""Sparse square retains source accumulation order."""

from _native_case_types import DP, X

CASES = [
    ("PolyElement.square", [X(DP(domain, "x", "y"), expression)], {})
    for domain in ["QQ", "RR"]
    for expression in ["0", "x", "x+y+2", "x**2+x*y/3+y**2/7+2"]
]
