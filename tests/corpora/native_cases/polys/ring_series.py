"""Ordinary, Laurent and Puiseux series over the shared table."""

from _native_case_types import DP, RF, UP, UR, E, X

CASES = []


def add(name, args, **kwargs):
    CASES.append((name, args, kwargs))


for domain in ("QQ", "ZZ", "GF(7)"):

    def p(text, domain=domain):
        return X(DP(domain, "x", "y"), text)

    x, y = p("x"), p("y")
    for name in (
        "rs_exp",
        "rs_atan",
        "rs_asin",
        "rs_atanh",
        "rs_asinh",
        "rs_LambertW",
        "rs_tan",
        "rs_sin",
        "rs_cos",
        "rs_sinh",
        "rs_cosh",
        "rs_tanh",
        "rs_cos_sin",
        "rs_cosh_sinh",
        "_atan",
        "_atanh",
        "_tan1",
        "_tanh",
    ):
        for n in (1, 4):
            add(name, [p("x + x**2"), x, n])
    for name in ("rs_log", "rs_series_inversion", "_series_inversion1"):
        add(name, [p("1 + x + x**2"), x, 5])
    add("rs_cot", [x, x, 5])
    for name in ("rs_trunc", "rs_square", "rs_newton"):
        add(name, [p("x**3 + 2*x + y"), x, 4])
    for name in (
        "rs_diff",
        "rs_integrate",
        "rs_is_puiseux",
        "_has_constant_term",
        "_get_constant_term",
    ):
        add(name, [p("x**3 + 2*x + y"), x])
    add("rs_mul", [p("x + y"), p("1 + x"), x, 3])
    for n in (0, 3, -2, E("Rational(1,2)")):
        add("rs_pow", [p("1 + x"), n, x, 4])
    for n in (2, -2):
        add("rs_nth_root", [p("1 + x"), n, x, 4])
    for n in (-2, 3):
        for name in ("mul_xin", "pow_xin"):
            add(name, [p("x + x**2"), 0, n])
    add("_invert_monoms", [X(DP(domain, "x"), "x**3 + 2*x + 1")])
    add("rs_compose_add", [p("x**2 - 2"), p("x**2 - 3")])
    for inverse in (False, True):
        add("rs_hadamard_exp", [p("x**3 + 2*x + 1")], inverse=inverse)
    add("rs_subs", [p("x + x*y + y**2"), {x: p("x + y")}, x, 4])
    add("rs_series_reversion", [p("x + x**2"), x, 5, y])
    for concur in (0, 1):
        add("rs_series_from_list", [p("x + x**2"), [1, 2, 3], x, 5], concur=concur)
    add("rs_series_from_list", [x, [p("y"), p("y**2"), p("1")], x, 4])
    for name in ("rs_sin", "rs_cos", "rs_exp", "rs_tan", "rs_atan"):
        add("rs_fun", [p("x + x**2"), RF(name), x, 4])

# Rational exponents and negative valuations, with a real Puiseux parent.
r = UR("QQ", "x")
x = UP(r, {(1,): 1})
half = X("QQ", "1/2")
p = UP(r, {(half,): 1, (1,): 1})
one_p = UP(r, {(0,): 1, (half,): 1})
for name in (
    "rs_exp",
    "rs_atan",
    "rs_asin",
    "rs_atanh",
    "rs_asinh",
    "rs_LambertW",
    "rs_tan",
    "rs_sin",
    "rs_cos",
    "rs_sinh",
    "rs_cosh",
    "rs_tanh",
    "rs_cos_sin",
    "rs_cosh_sinh",
):
    add(name, [p, x, 3])
for name in ("rs_log", "rs_series_inversion", "_series_inversion1"):
    add(name, [one_p, x, 3])
for name in (
    "rs_diff",
    "rs_integrate",
    "rs_is_puiseux",
    "_has_constant_term",
    "_get_constant_term",
):
    add(name, [p, x])
for name in ("rs_trunc", "rs_square"):
    add(name, [p, x, X("QQ", "3/2")])
add("rs_mul", [p, one_p, x, 3])
for n in (0, 3, -2, E("Rational(1,2)")):
    add("rs_pow", [one_p, n, x, 3])
add("rs_nth_root", [one_p, 2, x, 3])
add("rs_cot", [p, x, 3])
for name in ("mul_xin", "pow_xin"):
    add(name, [p, 0, X("QQ", "-1/2")])
add("rs_series_from_list", [p, [1, 2, 3], x, 3])
add("rs_fun", [p, RF("rs_sin"), x, 3])
for name in ("rs_trunc", "rs_square"):
    add(name, [UP(r, {(-2,): 1, (1,): 2}), x, 3])
add("rs_series_inversion", [UP(r, {(1,): 1, (2,): 1}), x, 4])

# Binding, keyword names, zero and wrong-generator behavior.
q = lambda text: X(DP("QQ", "x", "y"), text)
add("rs_sin", [], p=q("x"), x=q("x"), prec=4)
add("rs_square", [], p1=q("x"), x=q("x"), prec=3)
add("rs_sin", [q("0"), q("x"), 4])
add("rs_sin", [q("x"), q("x + y"), 4])
add("rs_sin", [q("x"), q("x")])
add("rs_sin", [q("x"), q("x"), 3], unknown=True)

# Puiseux exponent denominators must be applied before coercion into ZZ.
r = UR("ZZ", "x")
x = UP(r, {(1,): 1})
for coefficient in (1, 2, 3):
    add("rs_integrate", [UP(r, {(X("QQ", "1/2"),): coefficient}), x])
add("rs_integrate", [UP(r, {(3,): 1}), x])

# Seed 1795140855: an invalid index must raise, never unwind Rust. Empty
# term iteration is still accepted, matching the source (no preflight reject).
for operation in ("pow_xin", "mul_xin"):
    for source in ("1", "x+x**2", "0"):
        for index in (2, 99):
            add(operation, [X(DP("QQ", "x", "y"), source), index, -2])
    add(operation, [UP(UR("QQ", "x", "y"), {(0, 0): 1}), 2, -2])
    add(operation, [X(DP("ZZ", "x", "y"), "x+x**2"), 2, -2])
