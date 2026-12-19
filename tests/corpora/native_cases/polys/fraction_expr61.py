"""Source fraction expression and ground-conversion reference cases."""

from _native_case_types import E, X

CASES = []
for domain in ("ZZ(x,y)", "QQ(x,y)"):
    for expression in ("0", "5", "x/(y+1)", "(x+1)/(x-y)"):
        CASES.append(("FracElement.as_expr", [X(domain, expression)], {}))
        CASES.append(
            ("FracElement.as_expr", [X(domain, expression), E("a"), E("b")], {})
        )
    CASES.append(("FracElement.as_expr", [X(domain, "x/y"), E("a")], {}))
    for element in (2, E("2/3"), E("sqrt(2)"), E("t"), None, X("ZZ", "7")):
        CASES.append(("FracElement._extract_ground", [X(domain, "x/y"), element], {}))
