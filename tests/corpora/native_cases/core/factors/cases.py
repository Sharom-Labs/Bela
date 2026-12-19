"""Owned Factors records exercise the complete public class algebra."""

from _native_case_types import RO, E


def F(**d):
    return RO(
        "sympy.core.exprtools.Factors", factors={E(k): E(str(v)) for k, v in d.items()}
    )


CASES = [("Factors.as_expr", [f], {}) for f in [F(), F(x=2, y=-1), F(**{"0": 1})]]
for name in ["mul", "normal", "div", "quo", "rem", "gcd", "lcm"]:
    CASES += [
        (f"Factors.{name}", [F(x=3, y=2), other], {})
        for other in [F(x=1, z=4), {E("x"): 2}, E("x**2"), 0, None]
    ]
CASES += [
    ("Factors.pow", [F(x=2, y=-1), n], {})
    for n in [0, 3, -1, True, E("2"), F(**{"2": 1})]
]
