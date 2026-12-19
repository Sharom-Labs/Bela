"""Singularity metadata from genuine builtin/undefined function classes."""

from _native_case_types import FH, C, E, T

CLASSES = (
    "Function",
    "re",
    "im",
    "sign",
    "Abs",
    "arg",
    "conjugate",
    "exp",
    "log",
    "LambertW",
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "sinc",
    "gamma",
    "asin",
    "acos",
    "asec",
    "acsc",
    "atan",
    "acot",
    "atan2",
    "erf",
    "sinh",
)
POINTS = ("0", "1", "-1", "I", "-I", "oo", "zoo", "nan", "x", "-1/E")
CASES = [
    ("Function.is_singular", [C(name), E(point)], {})
    for name in CLASSES
    for point in POINTS
]
CASES += [
    ("Function.is_singular", [FH("f(x)"), None], {}),
    ("Function.is_singular", [C("Function"), [1, 2]], {}),
    ("Function.is_singular", [C("Abs"), [1, 2]], {}),
    ("Function.is_singular", [C("exp"), 1], {}),
    ("Function.is_singular", [C("log"), 1], {}),
    ("Function.is_singular", [C("atan"), 1], {}),
]
CASES += [
    ("Function.is_singular", [C(name), argument], {})
    for name in ("exp", "log", "atan")
    for argument in (T("x"), None, [1])
]
