"""Source fraction sort keys, comparisons and constructor fields."""

from _native_case_types import OB, ST, T, X

CASES = []
for domain in ("ZZ(x,y)", "QQ(x,y)"):
    for formula in ("0", "x", "x/(y+1)", "(x+1)/(x-y)", "(x/2+1/3)/(y+1)"):
        value = X(domain, formula)
        CASES.append(("FracElement.sort_key", [value], {}))
        CASES.append(("FracElement.__getnewargs__", [value], {}))
    for left, right in (
        ("0", "x"),
        ("x", "y"),
        ("x", "x"),
        ("-x", "x"),
        ("x/(y+1)", "(x+1)/(y+1)"),
    ):
        a, b = X(domain, left), X(domain, right)
        for name in ("__lt__", "__le__", "__gt__", "__ge__"):
            CASES.append(("FracElement." + name, [a, b], {}))
        CASES.append(
            (
                "FracElement._cmp",
                [
                    a,
                    b,
                    ST(
                        "_obj_attr_get",
                        OB("sympy.polys.monomials.Monomial", ()),
                        T("as_expr"),
                    ),
                ],
                {},
            )
        )
    for name in ("__lt__", "__le__", "__gt__", "__ge__"):
        CASES.append(("FracElement." + name, [X(domain, "x"), 1], {}))

for name in ("sort_key", "__getnewargs__"):
    CASES.append(("FracElement." + name, [X("QQ(x)", "x**(2**70+1)")], {}))
