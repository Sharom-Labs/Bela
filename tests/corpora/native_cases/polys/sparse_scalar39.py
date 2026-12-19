"""Source-field coefficient summaries, including empty short circuits."""

from _native_case_types import DP, X

CASES = []
for domain, formula in (
    ("ZZ", "-6*x**2 + 9*x - 3"),
    ("QQ", "-x**2/2 + x/3"),
    ("ZZ", "0"),
):
    polynomial = X(DP(domain, "x"), formula)
    for method in ("content", "max_norm", "l1_norm", "canonical_unit"):
        CASES.append(("PolyElement." + method, [polynomial], {}))
# Source returns domain.zero without touching this deliberately non-callable arg.
CASES.append(("PolyElement._norm", [X(DP("ZZ", "x"), "0"), None], {}))
CASES.append(("PolyElement._norm", [X(DP("ZZ", "x"), "x"), None], {}))
