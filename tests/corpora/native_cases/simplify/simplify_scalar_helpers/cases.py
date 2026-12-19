"""Shared scalar simplification helpers, including keyword expansion hints."""

from _native_case_types import E

CASES = [
    ("sub_pre", [E("x**2-x")], {}),
    ("sub_post", [E("-(-x+y)")], {}),
    ("numer_expand", [E("(x+1)**2/(y+1)**2")], {}),
    ("denom_expand", [E("(x+1)**2/(y+1)**2")], {}),
    ("fraction_expand", [E("(x+1)**2/(y+1)**2")], {}),
    ("numer_expand", [E("(x+1)**2/(y+1)**2")], {"exact": True}),
    ("denom_expand", [E("(x+1)**2/(y+1)**2")], {"deep": False}),
    ("sqrt_depth", [E("sqrt(5+2*sqrt(6))")], {}),
    ("sqrt_depth", [E("sqrt(2)+sqrt(3)")], {}),
    (
        "sqrt_biquadratic_denest",
        [
            E("sqrt(8+3*sqrt(3)+2*sqrt(6)*sqrt(2+sqrt(3)))"),
            E("8+3*sqrt(3)"),
            E("2*sqrt(6)"),
            E("2+sqrt(3)"),
            E("43+24*sqrt(3)"),
        ],
        {},
    ),
]
