"""Leading polynomial elements and raw coefficient selection."""

from _native_case_types import DP, X

CASES = []
for formula in ("0", "2", "3*x*y + y**2 - 5", "x**2/2 - 3*y + 1"):
    ring = DP("QQ", "x", "y")
    value = X(ring, formula)
    for method in ("leading_monom", "leading_term"):
        CASES.append(("PolyElement." + method, [value], {}))
    for argument in (1, X(ring, "x*y"), X(ring, "y"), X(ring, "x+y"), X(ring, "2*x")):
        CASES.append(("PolyElement.coeff", [value, argument], {}))
for method in ("leading_monom", "leading_term"):
    CASES.append(("PolyElement." + method, [X(DP("ZZ", "x"), "3*x**(2**40) + 2")], {}))
