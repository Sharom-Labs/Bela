"""The Expr convenience method uses the shared Fourier-series builder."""

from _native_case_types import E

CASES = [
    ("Expr.fourier_series", [E("sin(x)"), (E("x"), E("-pi"), E("pi"))], {}),
    ("Expr.fourier_series", [E("x"), (E("x"), E("-pi"), E("pi"))], {}),
    ("Expr.fourier_series", [E("2")], {}),
]

CASES += [
    ("Symbol.as_dummy", [E("x")], {}),
    ("Symbol.as_dummy", [E("Symbol('u', commutative=False)")], {}),
    ("Symbol.as_dummy", [E("Symbol('p', positive=True)")], {}),
]

CASES += [
    ("Basic.as_dummy", [E("x")], {}),
    ("Basic.as_dummy", [E("Integral(x, (x, 0, 1))")], {}),
    ("Subs.evalf", [E("Subs(x+1, x, 2)")], {}),
    ("Subs.evalf", [E("Subs(sin(x), x, 1)"), 20], {}),
    ("Subs.evalf", [E("Subs(x+1, x, 2)")], {"n": 30}),
]
CASES += [("Subs.evalf", [E("Subs(x+1, x, 2)")], {"prec": 30})]

CASES += [
    ("Function.fdiff", [E(e)], {})
    for e in [
        "f(x)",
        "f(x**2)",
        "f(x,x**2)",
        "sin(x)",
        "sin(x**2)",
        "exp(x)",
        "exp(x**2)",
    ]
]
CASES += [("Function.fdiff", [E("f(x,y)"), i], {}) for i in [0, 2, 3, 1.0]]
