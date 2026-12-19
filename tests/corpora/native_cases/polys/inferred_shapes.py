"""Existing inference, root selection and coupled polynomial kernels."""

from _native_case_types import D, E, P, T

CASES = []
for name in ("sring", "sfield"):
    for exprs in (
        E("x + 2*y + 3*z"),
        [E("x/2+1/3"), E("y+1")],
        E("(x+1)/(x-1)"),
        [],
        E("3"),
    ):
        CASES.append((name, [exprs], {}))
    for kwargs in (
        {"domain": D("QQ")},
        {"extension": True},
        {"order": T("grlex")},
        {"field": True},
        {"expand": False},
        {"bogus": True},
    ):
        CASES.append((name, [[E("x**2/2+1/3"), E("x+1")], E("x")], kwargs))
for f in ("2*x**3-7*x**2+4*x+4", "x**2-2", "x**5+x+1", "x*y+1"):
    for index in (0, -1, 3):
        for radicals in (True, False):
            CASES.append(("Poly.root", [P(f), index], {"radicals": radicals}))
for expr in ("1/x**2", "-2/x", "(x+1)/(x**2+1)", "(2*x+1)/(3*x)", "(x+1)/(2*y)"):
    for kwargs in ({}, {"domain": D("QQ")}):
        CASES.append(("sfield", [E(expr)], kwargs))
