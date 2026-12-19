"""PDE separation and scalar solution post-processing."""

from _native_case_types import E, T

CASES = [
    (
        "pde_separate",
        [
            E("Derivative(f(x,y),x)-Derivative(f(x,y),y)"),
            E("f(x,y)"),
            [E("X(x)"), E("Y(y)")],
        ],
        {},
    ),
    (
        "pde_separate",
        [
            E("Derivative(f(x,y),x)-Derivative(f(x,y),y)"),
            E("f(x,y)"),
            [E("X(x)"), E("Y(y)")],
        ],
        {"strategy": T("add")},
    ),
    (
        "pde_separate_add",
        [
            E("Derivative(f(x,y),x)-Derivative(f(x,y),y)"),
            E("f(x,y)"),
            [E("X(x)"), E("Y(y)")],
        ],
        {},
    ),
    (
        "pde_separate_mul",
        [
            E("Derivative(f(x,y),x)-Derivative(f(x,y),y)"),
            E("f(x,y)"),
            [E("X(x)"), E("Y(y)")],
        ],
        {},
    ),
    (
        "pde_separate",
        [E("Derivative(f(x,y),x)"), E("f(x,y)"), [E("X(x)"), E("Y(y)")]],
        {"strategy": T("invalid")},
    ),
    ("pde_separate_mul", [E("Derivative(f(x,y),x)"), E("f(x,y)"), [E("X(x)")]], {}),
    (
        "solve_ics",
        [[E("Eq(f(x), C1*exp(x))")], [E("f(x)")], [E("C1")], {E("f(0)"): 2}],
        {},
    ),
    (
        "solve_ics",
        [
            [E("Eq(f(x), C1+C2*x)")],
            [E("f(x)")],
            [E("C1"), E("C2")],
            {E("f(0)"): 2, E("f(1)"): 5},
        ],
        {},
    ),
    (
        "odesimp",
        [
            E("Derivative(f(x),x)-f(x)"),
            E("Eq(f(x),C1*exp(x))"),
            E("f(x)"),
            T("1st_linear"),
        ],
        {},
    ),
    ("_invert", [E("2*x+1"), 3, E("x")], {}),
    ("_invert", [E("exp(x)"), E("y"), E("x")], {"domain": E("Reals")}),
]
