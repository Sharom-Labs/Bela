"""Scalar Gruntz helpers (no SubsSet receiver or dummy renaming)."""

from _native_case_types import E, T

CASES = [
    ("compare", [E("exp(x)"), E("x"), E("x")], {}),
    ("compare", [E("x"), E("exp(x)"), E("x")], {}),
    ("compare", [E("x"), E("x**2"), E("x")], {}),
    ("limitinf", [E("1/x"), E("x")], {}),
    ("limitinf", [E("exp(x)"), E("x")], {}),
    ("mrv_leadterm", [E("exp(x)"), E("x")], {}),
    ("mrv_leadterm", [E("exp(-x)+exp(-2*x)"), E("x")], {}),
    ("sign", [E("exp(x)"), E("x")], {}),
    ("sign", [E("-exp(x)"), E("x")], {}),
    ("sign", [E("a"), E("x")], {}),
    ("sign", [E("0"), E("x")], {}),
    ("sign", [1, E("x")], {}),
    ("sign", [T("x"), E("x")], {}),
]
