"""Parent equality across definitions, orders and non-ring operands."""

from _native_case_types import FG, RG, ST, D, T

CASES = []
for domain in ("ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"):
    parent = RG(domain + "[x]")
    for other in (
        parent,
        RG("ZZ[y]"),
        RG("QQ[x]"),
        D(domain),
        FG(domain, "x"),
        None,
        0,
    ):
        CASES.append(("PolyRing.__eq__", [parent, other], {}))
for left in ("lex", "grlex", "grevlex"):
    for right in ("lex", "grlex", "grevlex"):
        lhs = ST("_obj_slot", ST("ring", T("x,y"), D("QQ"), T(left)), T("getitem"), 0)
        rhs = ST("_obj_slot", ST("ring", T("x,y"), D("QQ"), T(right)), T("getitem"), 0)
        CASES.append(("PolyRing.__eq__", [lhs, rhs], {}))
