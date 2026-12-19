"""Literal ground remainder and zero-removal cases."""

from _native_case_types import DP, X

CASES = []
for domain in ("ZZ", "QQ"):
    for formula in ("0", "6", "7*x**2 + 6*y - 8"):
        value = X(DP(domain, "x", "y"), formula)
        for method in ("trunc_ground", "rem_ground"):
            for modulus in (0, 1, 2, 3, -3, 2**70 + 1):
                CASES.append(("PolyElement." + method, [value, modulus], {}))
        CASES.append(("PolyElement.strip_zero", [value], {}))
