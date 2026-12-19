"""Riccati helpers retaining the actual undefined function-class head."""

from _native_case_types import FH, E

CASES = (
    [("construct_c_case_3", [], {})]
    + [
        ("check_necessary_conds", [value, muls], {})
        for value, muls in [
            (2, [1, 2, 4]),
            (0, []),
            (-2, [1]),
            (1, [2]),
            (2, [3]),
            (E("2"), [E("2")]),
            (2**80, [2**80]),
            (2.5, [2]),
            (-1.5, [2]),
        ]
    ]
    + [
        (name, [E(expr), FH("f(x)"), E("x")], {})
        for name in ["match_riccati", "riccati_reduced"]
        for expr in [
            "diff(f(x),x)+f(x)**2-1",
            "diff(f(x),x)-x*f(x)**2-f(x)-x",
            "diff(f(x),x)+f(x)",
            "diff(f(x),x)+sin(f(x))",
        ]
    ]
)
