"""Source variable selection and maximum/minimum exponent wrappers."""

from _native_case_types import DP, X

CASES = []
ring = DP("ZZ", "x", "y")
for formula in ("0", "1", "2*x**3*y + x*y**2", "x**2 + y**3"):
    value = X(ring, formula)
    for name in ("degree", "tail_degree"):
        for args in ([value], [value, 0], [value, 1], [value, -1], [value, 2]):
            CASES.append(("PolyElement." + name, args, {}))
