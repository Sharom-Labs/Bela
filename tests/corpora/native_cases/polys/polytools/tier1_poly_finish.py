"""Puiseux parents, sparse series and real/complex root approximations."""

from _native_case_types import ST, D, E, K, T

CASES = []
for symbols in (T("x"), T("x,y"), [E("x"), E("y")]):
    for domain in (D("QQ"), D("ZZ")):
        CASES.append(("puiseux_ring", [symbols, domain], {}))
CASES += [
    ("puiseux_ring", [T("x,x"), D("QQ")], {}),
    ("puiseux_ring", [T(""), D("QQ")], {}),
]
for expression in (
    "sin(x)",
    "exp(x)",
    "log(1+x)",
    "(1+x)**Rational(1,2)",
    "sin(x)+cos(y)",
    "sin(sqrt(x))",
):
    for prec in (3, 6):
        CASES.append(("rs_series", [E(expression), E("x"), prec], {}))
CASES += [
    ("rs_series", [E("exp(x)"), E("x"), E("Rational(7,2)")], {}),
    ("rs_series", [E("exp(x)"), E("x"), 2.5], {}),
]
for index in (0, 1, 2):
    for digits in (6, 15, 25):
        for raw in (False, True):
            CASES.append(
                (
                    "ComplexRootOf.eval_approx",
                    [
                        ST(
                            "ComplexRootOf.__new__",
                            K("ComplexRootOf"),
                            E("x**3-x-1"),
                            E("x"),
                            index,
                        ),
                        digits,
                    ],
                    {"return_mpmath": raw},
                )
            )
