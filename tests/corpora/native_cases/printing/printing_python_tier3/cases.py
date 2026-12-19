"""Python program declarations, escaping, containers and settings."""

from _native_case_types import MM, ST, UF, E, T

CASES = [
    ("python", [E(expr)], {})
    for expr in (
        "x+y",
        "sin(x)",
        "f(x)+g(y)",
        "Rational(1,3)",
        "Float('1.2')",
        "pi",
        "I",
        "oo",
        "Eq(x,1)",
        "Integral(sin(x),x)",
        "Derivative(f(x),x)",
        "Symbol('for')+Symbol('for_')",
        "Symbol('x_{1}')",
        "Symbol('lambda_{x}')",
        "ImmutableMatrix([[x,1],[2,y]])",
    )
]
CASES += [
    ("python", [T("x")], {}),
    ("python", [None], {}),
    ("python", [True], {}),
    ("python", [1], {}),
    ("python", [1.2], {}),
    ("python", [[E("x"), 1, T("s")]], {}),
    ("python", [(E("x"),)], {}),
    ("python", [{E("y"): 1, E("x"): 2}], {}),
    ("python", [MM("[[x,1],[2,y]]")], {}),
    ("python", [E("x*y+x")], {"order": T("none")}),
    ("python", [E("x+y")], {"unknown": True}),
    ("python", [MM("[[],[]]")], {}),
    ("python", [E("x")], {"perm_cyclic": False}),
    ("print_python", [E("x+y")], {}),
    ("print_python", [E("Symbol('for')")], {}),
]

CASES += [
    ("python", [value], {})
    for value in (
        UF("lambda", E("x")),
        UF("lambda", UF("lambda", E("x"))),
        ST("diff", UF("lambda", E("x")), E("x")),
        UF("sin", E("x")),
        UF("abs", E("x")),
        UF("_obj_call", E("x")),
        UF("__version__", E("x")),
    )
]
