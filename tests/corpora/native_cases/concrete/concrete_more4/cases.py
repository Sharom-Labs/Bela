"""Gosper normal form in polynomial and expression representations."""

from _native_case_types import E, P

CASES = [
    ("gosper_normal", [True, 1, E("x")], {}),
    (
        "gosper_normal",
        [P("x**2+1"), E("x+1"), E("x")],
        {},
    ),
    ("gosper_normal", [E("4*x+5"), E("2*(4*x+1)*(2*x+3)"), E("x")], {}),
    ("gosper_normal", [E("4*x+5"), E("2*(4*x+1)*(2*x+3)"), E("x")], {"polys": False}),
    ("gosper_normal", [E("x**2+1"), E("x+1"), E("x")], {}),
]
