"""Reviewed LambdaPrinter adapter cases; default mathematics also runs in C."""

from _native_case_types import E, M, T

CASES = [
    ("lambdarepr", [E("x**2 + sin(x)")], {}),
    ("lambdarepr", [E("sqrt(x)")], {}),
    ("lambdarepr", [E("And(x > 0, y < 1)")], {}),
    ("lambdarepr", [E("Piecewise((x, x > 0), (0, True))")], {}),
    ("lambdarepr", [M("((x, 1), (0, y))")], {}),
    ("lambdarepr", [[E("x"), E("y**2")]], {}),
    ("lambdarepr", [T("x + 1")], {}),
    ("lambdarepr", [2], {}),
    ("lambdarepr", [E("sin(x)")], {"fully_qualified_modules": False}),
    ("lambdarepr", [E("sin(x)")], {"user_functions": {T("sin"): T("custom")}}),
    ("lambdarepr", [E("x")], {"foo": 1}),
    ("lambdarepr", [E("x")], {"standard": T("python2")}),
]
