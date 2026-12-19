"""Raw numerical tuples and integer parts at multiple precisions."""

from _native_case_types import E, T

CASES = []
for expr in [
    "0",
    "1",
    "Rational(2,3)",
    "pi",
    "I*pi",
    "sqrt(2)+I*sqrt(3)",
    "sin(1)",
    "oo",
    "zoo",
]:
    for prec in (20, 53, 100):
        CASES.append(("evalf", [E(expr), prec, {}], {}))
CASES.extend(
    [
        (
            "evalf",
            [E("x+I*y"), 53, {T("subs"): {E("x"): E("pi"), E("y"): E("sqrt(2)")}}],
            {},
        ),
        (
            "evalf",
            [E("sin(1)"), 53, {T("maxprec"): 200, T("strict"): True, T("chop"): False}],
            {},
        ),
        ("evalf", [E("pi+I/10**30"), 53, {T("chop"): True}], {}),
    ]
)
for expr in ["Rational(7,3)", "-Rational(7,3)", "pi+I*sqrt(2)", "-pi-I*sqrt(2)", "0"]:
    for no in (-1, 1):
        for ints in (False, True):
            CASES.append(("get_integer_part", [E(expr), no, {}], {"return_ints": ints}))
