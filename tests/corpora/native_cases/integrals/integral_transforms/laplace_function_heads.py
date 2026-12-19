"""Laplace helper dictionaries contain actual function classes."""

from _native_case_types import FH, E

CASES = [
    (
        "laplace_correspondence",
        [E("s*LaplaceTransform(f(t),t,s)-f(0)"), {FH("f(t)"): FH("g(s)")}],
        {},
    ),
    (
        "laplace_correspondence",
        [E("InverseLaplaceTransform(g(s),s,t,0)"), {FH("f(t)"): FH("g(s)")}],
        {},
    ),
    (
        "laplace_correspondence",
        [
            E("LaplaceTransform(f(t),t,s)+LaplaceTransform(g(t),t,s)"),
            {FH("f(t)"): FH("h(s)"), FH("g(t)"): FH("j(s)")},
        ],
        {},
    ),
    ("laplace_correspondence", [E("x+1"), {}], {}),
    ("laplace_correspondence", [[1, 2], {}], {}),
    (
        "laplace_initial_conds",
        [
            E(
                "s**3*g(s)-s**2*f(0)-s*Subs(Derivative(f(t),t),t,0)-Subs(Derivative(f(t),(t,2)),t,0)"
            ),
            E("t"),
            {FH("f(t)"): [2, 4, 8]},
        ],
        {},
    ),
    (
        "laplace_initial_conds",
        [E("f(0)+g(0)"), E("t"), {FH("f(t)"): [1], FH("g(t)"): [3]}],
        {},
    ),
    ("laplace_initial_conds", [E("f(0)"), E("t"), {FH("f(t)"): []}], {}),
]
