"""Maxima expression adapters: native C inputs and source errors."""

from _native_case_types import E, T

CASES = []
for method, values in (
    (
        "maxima_expand",
        [E("(x+1)**3"), E("sin(x+y)"), E("Rational(1,3)"), None, 1, T("x")],
    ),
    (
        "maxima_float",
        [E("Rational(1,3)"), E("pi"), E("sqrt(2)"), E("x"), None, 1, T("x")],
    ),
    (
        "maxima_trigexpand",
        [E("sin(x+y)"), E("cos(2*x)"), E("(x+1)**2"), None, 1, T("x")],
    ),
    ("maxima_csc", [E("x"), E("pi/2"), E("0"), 1, None, T("x")]),
    ("maxima_sec", [E("x"), E("pi"), E("0"), 1, None, T("x")]),
):
    for value in values:
        CASES.append(("MaximaHelpers." + method, [value], {}))
for method in ("maxima_sum", "maxima_product"):
    for expr, low, high in [
        ("x", 1, 4),
        ("x**2", 1, 5),
        ("1/x", 1, 4),
        ("x", 4, 1),
        ("x", 1, E("n")),
    ]:
        CASES.append(("MaximaHelpers." + method, [E(expr), E("x"), low, high], {}))
    CASES.append(("MaximaHelpers." + method, [E("x"), E("x"), 0], {}))
    CASES.append(("MaximaHelpers." + method, [E("x"), E("x"), 0, 2], {"unexpected": 1}))
