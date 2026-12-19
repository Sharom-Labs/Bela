"""ODE/PDE result shapes and numerical roots through the shared table."""

from _native_case_types import E, T

CASES = []
for eq in (E("x"), E("C1+x"), [E("C1"), E("C3")], E("Eq(f(x),C1*exp(x))")):
    for num in (1, 0, 3):
        CASES.append(("get_numbered_constants", [eq], {"num": num}))
CASES += [
    ("get_numbered_constants", [E("K1+x")], {"start": 0, "prefix": T("K"), "num": 3}),
    ("get_numbered_constants", [1], {}),
    ("get_numbered_constants", [None], {}),
]
for eq in ("Derivative(f(x),x)-f(x)", "Derivative(f(x),x)-x"):
    for xi, eta in ((0, "f(x)"), (1, "0"), (0, "1")):
        sols = [{E("xi(x,f(x))"): xi, E("eta(x,f(x))"): E(eta)}]
        for func in (None, E("f(x)")):
            CASES.append(("checkinfsol", [E(eq), sols], {"func": func}))
CASES += [
    ("checkinfsol", [E("Derivative(f(x),x)-f(x)"), []], {}),
    ("checkinfsol", [E("Derivative(f(x),x)-f(x)"), [{}]], {}),
]
for eq in (
    "Derivative(f(x,y),x)+Derivative(f(x,y),y)",
    "Derivative(f(x,y),x)-f(x,y)",
    "Derivative(f(x,y),x)+Derivative(f(x,y),y)-1",
):
    for hint in ("default", "all", "all_Integral"):
        CASES.append(("pdsolve", [E(eq)], {"hint": T(hint)}))
CASES += [
    (
        "pdsolve",
        [E("Derivative(f(x,y),x)+Derivative(f(x,y),y)"), E("f(x,y)")],
        {"dict": True},
    ),
    ("pdsolve", [E("x")], {}),
    ("pdsolve", [E("Derivative(f(x,y),x)")], {"hint": T("bad")}),
]
for equation, guess in (
    ("x**2-2", 1),
    ("cos(x)-x", 1),
    ("sin(x)", 3),
    ("x**2+2", E("I")),
):
    for dictionary in (False, True):
        CASES.append(("nsolve", [E(equation), guess], {"dict": dictionary}))
for dictionary in (False, True):
    CASES.append(
        (
            "nsolve",
            [[E("x+y-3"), E("x-y-1")], [E("x"), E("y")], [1, 1]],
            {"dict": dictionary},
        )
    )
CASES += [
    ("nsolve", [E("cos(x)-x"), 1], {"prec": 30}),
    ("nsolve", [E("x-1"), E("x"), 0], {}),
    ("nsolve", [], {}),
    ("nsolve", [E("x")], {}),
    ("nsolve", [E("x"), E("x"), 1, 2], {}),
    ("nsolve", [[E("x")], 1], {}),
    ("nsolve", [E("x"), 1], {"method": T("newton")}),
    ("nsolve", [E("x"), 1], {"J": None}),
    ("nsolve", [E("x"), 1], {"solver": T("bad")}),
]
