"""Groebner tools over ring elements, including F5 labeled values."""

from _native_case_types import DP, RG, O, T, X

CASES = []


def add(name, args, **kwargs):
    CASES.append(("groebnertools." + name, args, kwargs))


for domain in ("ZZ", "QQ", "GF(5)"):
    r = RG(domain + "[x,y]")
    p = lambda text, domain=domain: X(DP(domain, "x", "y"), text)
    f, g = p("x**2 - y"), p("x*y - 1")
    for method in (None, T("buchberger"), T("f5b"), T("invalid")):
        add("groebner", [[f, g], r], method=method)
    add("groebner", [[], r])
    add("spoly", [f, g, r])
    for name in ("red_groebner", "is_groebner", "is_minimal", "is_reduced"):
        for basis in ([], [f], [f, g], [p("x - y**2"), p("y**3 - 1")]):
            add(name, [basis, r])
    for name in ("groebner_gcd", "groebner_lcm"):
        add(name, [p("(x+y)*(x+1)"), p("(x+y)*(y+1)")])
    s, t = ((1, 0), 1), ((0, 1), 2)
    a, b = (s, f, 1), (t, g, 2)
    for value in (a, b):
        for name in ("Sign", "Polyn", "Num", "lbp_key"):
            add(name, [value])
    add("sig", [(1, 2), 3])
    add("lbp", [s, f, 4])
    add("sig_mult", [s, (2, 1)])
    add("critical_pair", [a, b, r])
    # lcm(LM(f), LM(g))=(2,1); the larger signature is y*s.
    cp = (
        ((1, 1), 1),
        ((0, 1), X(domain, "1")),
        a,
        ((1, 1), 2),
        ((1, 0), X(domain, "1")),
        b,
    )
    add("cp_key", [cp, r])
    add("s_poly", [cp])
    add("cp_cmp", [cp, cp])
    for u, v in ((a, b), (b, a), (a, a)):
        add("lbp_cmp", [u, v])
    for basis in ([], [a], [a, b]):
        add("is_rewritable_or_comparable", [s, 3, basis])
        add("f5_reduce", [a, basis])
    for o in ("lex", "grlex", "grevlex"):
        add("sig_key", [s, O(o)])
        for u, v in ((s, t), (t, s), (s, s)):
            add("sig_cmp", [u, v, O(o)])

# Labeled arithmetic, preserving signature selection and module number.
for domain in ("ZZ", "QQ", "GF(5)"):
    p = lambda text, domain=domain: X(DP(domain, "x", "y"), text)
    a = (((1, 0), 1), p("x**2 - y"), 3)
    b = (((0, 1), 2), p("x*y - 1"), 5)
    for f, g in ((a, b), (b, a), (a, a)):
        add("lbp_sub", [f, g])
    for monom in ((0, 0), (1, 2)):
        add("lbp_mul_term", [a, (monom, X(domain, "2"))])
