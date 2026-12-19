"""All-variable source degree wrappers."""

from _native_case_types import DP, X

CASES = []
for ring in (DP("ZZ", "x"), DP("QQ", "x", "y")):
    for formula in ("0", "1", "2*x**3 + x", "x**2 + 1"):
        for name in ("degrees", "tail_degrees"):
            CASES.append(("PolyElement." + name, [X(ring, formula)], {}))
for formula in ("2*x**3*y + x*y**2", "x**2 + y**3"):
    for name in ("degrees", "tail_degrees"):
        CASES.append(("PolyElement." + name, [X(DP("ZZ", "x", "y"), formula)], {}))
