"""Function ordering from genuine builtin and undefined function classes."""

from _native_case_types import FH, C

CASES = [
    ("Function.class_key", [C(name)], {})
    for name in (
        "Function",
        "exp",
        "log",
        "sin",
        "cos",
        "tan",
        "cot",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "conjugate",
        "re",
        "im",
        "arg",
        "Abs",
        "asin",
        "atan2",
        "gamma",
        "erf",
        "floor",
        "ceiling",
        "factorial",
        "Heaviside",
        "besselj",
        "sinc",
    )
]
CASES += [
    ("Function.class_key", [FH(application)], {})
    for application in ("f(x)", "g(x,y)", "h()", "sin(x)", "gamma(x)")
]
