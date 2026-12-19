"""Ordered term projections and source expression-helper delegation."""

from _native_case_types import DP, E, O, X

CASES = []
for domain, symbols, formula in (
    ("ZZ", ("x",), "0"),
    ("QQ", ("x",), "x**2/2 - 3*x + 2"),
    ("ZZ", ("x", "y"), "2*x**2 + 3*y**3 - 1"),
):
    value = X(DP(domain, *symbols), formula)
    for method in ("terms", "coeffs", "monoms", "leading_expv", "sort_key", "as_expr"):
        CASES.append(("PolyElement." + method, [value], {}))
    for method in ("terms", "coeffs", "monoms"):
        CASES.append(("PolyElement." + method, [value, O("grlex")], {}))
    CASES.append(("PolyElement.as_expr", [value, E("u")], {}))
CASES += [("PolyElement.as_expr", [X(DP("ZZ", "x", "y"), "x + y"), E("u"), E("v")], {})]
