"""Distributed module arithmetic, structural queries and normal forms."""

from _native_case_types import D, O, X

CASES = []
for domain in ("ZZ", "QQ"):
    k = D(domain)
    c = lambda n, domain=domain: X(domain, str(n))
    f = [((0, 2, 0), c(2)), ((1, 0, 1), c(-1)), ((0, 0, 0), c(3))]
    g = [((0, 1, 0), c(1)), ((0, 0, 0), c(-1))]
    for value in ([], f, g):
        for name in ("sdm_LC",):
            CASES.append((name, [value, k], {}))
        for name in ("sdm_LM", "sdm_LT", "sdm_to_dict", "sdm_deg", "sdm_ecart"):
            CASES.append((name, [value], {}))
        for order in ("lex", "grlex", "grevlex"):
            o = O(order)
            CASES.append(("sdm_sort", [value, o], {}))
            CASES.append(("sdm_from_dict", [dict(value), o], {}))
            CASES.append(("sdm_add", [value, g, o, k], {}))
            CASES.append(("sdm_mul_term", [value, ((1, 0), c(2)), o, k], {}))
    CASES.append(("sdm_strip", [f + [((0, 0, 0), c(0))]], {}))
    CASES.append(("sdm_from_dict", [{(0, 1): c(0), (0, 2): c(2)}, O("lex")], {}))
CASES.append(("sdm_zero", [], {}))
for a, b in (((0, 1, 2), (0, 2, 3)), ((0, 1), (1, 2)), ((1, 2), (1, 1))):
    CASES.append(("sdm_monomial_divides", [a, b], {}))

k = D("QQ")
one, minus = X("QQ", "1"), X("QQ", "-1")
f = [((0, 2, 0), one), ((0, 0, 1), minus)]
g = [((0, 1, 1), one), ((0, 0, 0), minus)]
h = [((1, 1, 0), one)]
for order in ("lex", "grlex", "grevlex"):
    o = O(order)
    for a, b in ((f, g), (f, h), ([], g)):
        CASES.append(("sdm_spoly", [a, b, o, k], {}))
        CASES.append(("sdm_spoly", [a, b, o, k], {"phantom": (a, b)}))
    for name in ("sdm_nf_mora", "sdm_nf_buchberger", "sdm_nf_buchberger_reduced"):
        for a, basis in ((f, [g]), (f, [f, g]), ([], [g]), (g, [])):
            CASES.append((name, [a, basis, o, k], {}))
            if name != "sdm_nf_buchberger_reduced":
                CASES.append((name, [a, basis, o, k], {"phantom": (a, basis)}))

from _native_case_types import E

for domain in ("ZZ", "QQ"):
    for order in ("lex", "grlex", "grevlex"):
        for vector in ([E("x**2+y**2"), E("2*z")], [0, E("x+1"), 0], [0, 0]):
            CASES.append(
                (
                    "sdm_from_vector",
                    [vector, O(order), D(domain)],
                    {"gens": (E("x"), E("y"), E("z"))},
                )
            )
    for terms in (
        [],
        [((1, 0, 0, 1), X(domain, "2")), ((0, 2, 0, 0), X(domain, "1"))],
        [((2, 0, 0, 0), X(domain, "3"))],
        [((0, 1, 0, 0), X(domain, "1")), ((0, 1, 0, 0), X(domain, "2"))],
    ):
        for n in (None, 0, 1, 4, -1):
            CASES.append(
                (
                    "sdm_to_vector",
                    [terms, (E("x"), E("y"), E("z")), D(domain)],
                    {"n": n},
                )
            )
