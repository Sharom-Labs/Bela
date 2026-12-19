"""Literal scalar-wrapper results and errors, checked against live SymPy."""

from _native_case_types import DP, X

CASES = []
for domain in ("ZZ", "QQ"):
    parent = DP(domain, "x", "y")
    for expression in ("0", "6", "6*x**2 + 4*y - 2", "-3*x + y"):
        value = X(parent, expression)
        for method in ("__neg__", "monic", "primitive"):
            CASES.append(("PolyElement." + method, [value], {}))
        for method in ("mul_ground", "quo_ground"):
            for scalar in (0, 1, -2, 3):
                CASES.append(("PolyElement." + method, [value, scalar], {}))
        CASES.append(
            ("PolyElement.extract_ground", [value, X(parent, "10*x + 20*y")], {})
        )
    CASES.append(("PolyElement.extract_ground", [X(parent, "0"), X(parent, "0")], {}))
for parent, expression in (
    (DP("QQ<sqrt(2)>", "x"), "(1 + sqrt(2))*x**2 + sqrt(2)"),
    (DP("ZZ", "x"), "6*x**(2**128 + 1) + 4"),
):
    value = X(parent, expression)
    for method in ("__neg__", "monic", "primitive"):
        CASES.append(("PolyElement." + method, [value], {}))
    for method in ("mul_ground", "quo_ground"):
        CASES.append(("PolyElement." + method, [value, 2], {}))
    CASES.append(("PolyElement.extract_ground", [value, value], {}))
