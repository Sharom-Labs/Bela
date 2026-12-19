"""Genuine native DiffCache owners, cancellation and Bessel chain rules."""

from _native_case_types import OB, E, T

CLASS = "sympy.integrals.heurisch.DiffCache"
FUNCTIONS = [
    "besselj",
    "bessely",
    "hankel1",
    "hankel2",
    "besseli",
    "besselk",
    "jn",
    "yn",
]
EXPRESSIONS = ["x", "3", "sin(x)", "exp(x)", "(x**2-1)/(x-1)"] + [
    f"{f}(n,x**2)" for f in FUNCTIONS
]
CASES = [("DiffCache.get_diff", [OB(CLASS, E("x")), E(f)], {}) for f in EXPRESSIONS]
CASES += [
    (
        "DiffCache.get_diff",
        [OB(CLASS, E("x"), cache={E("sin(x)"): value}), E("sin(x)")],
        {},
    )
    for value in [None, 17, E("x**2")]
]
CASES += [
    ("DiffCache.get_diff", [OB(CLASS, E("x")), value], {})
    for value in [None, 0, [], {}, T("x")]
]
CASES += [
    ("DiffCache.get_diff", [], {}),
    ("DiffCache.get_diff", [None], {}),
    ("DiffCache.get_diff", [None, None, None], {}),
]
