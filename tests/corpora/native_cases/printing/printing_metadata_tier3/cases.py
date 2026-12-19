"""Precedence and printer conventions: plain values retain their types."""

from _native_case_types import DP, MM, C, E, T, X

CASES = []
for expression in (
    "x",
    "x+y",
    "-x*y",
    "x/y",
    "x**y",
    "-2",
    "Rational(1,3)",
    "-Rational(1,3)",
    "Float('1.2')",
    "-Float('1.2')",
    "sin(x)",
    "f(x)",
    "Eq(x,y)",
    "Integral(x,x)",
    "Derivative(f(x),x)",
    "Sum(x,(x,1,3))",
    "UnevaluatedExpr(x+y)",
    "UnevaluatedExpr(x)",
    "Lambda(x,x+1)",
    "oo",
    "-oo",
    "Max(x,y)",
):
    for name in ("precedence", "precedence_traditional"):
        CASES.append((name, [E(expression)], {}))
for value in (None, True, -2, 2, -1.2, T("x"), [], [E("x")], C("Mul")):
    for name in ("precedence", "precedence_traditional"):
        CASES.append((name, [value], {}))
for name in (
    "precedence_Integer",
    "precedence_Rational",
    "precedence_Float",
    "precedence_Mul",
):
    for expression in (
        "-2",
        "2",
        "-Rational(1,3)",
        "Rational(1,3)",
        "Float('1.2')",
        "x",
        "-x*y",
    ):
        CASES.append((name, [E(expression)], {}))
    CASES.append((name, [1], {}))
for expression in ("x", "x+y", "-2", "Rational(1,3)", "UnevaluatedExpr(x+y)"):
    CASES.append(("precedence_UnevaluatedExpr", [E(expression)], {}))
for expression in ("x", "x**2", "x*y", "x+y", "1", "-1", "0", "Rational(1,3)"):
    value = X(DP("QQ", "x", "y"), expression)
    for name in ("precedence", "precedence_PolyElement", "precedence_traditional"):
        CASES.append((name, [value], {}))
for expression in ("x", "x/y", "x+y", "1", "0", "(x+y)/(x-y)"):
    value = X("QQ(x,y)", expression)
    for name in ("precedence", "precedence_FracElement", "precedence_traditional"):
        CASES.append((name, [value], {}))
for text in (
    "",
    "x",
    "x12",
    "a_x^1",
    "var_sub1__sup_sub2",
    "x_{12}",
    "x__1_2^3",
    "_x",
    "^x",
    "x___y",
    "λ१२",
    "a𝟙𝟚",
    "a²",
    "a_1_2__3__4",
):
    CASES.append(("split_super_sub", [T(text)], {}))
for value in (None, False, 0, [], 1, [1]):
    CASES.append(("split_super_sub", [value], {}))
for expression in (
    "x",
    "x+y",
    "x*y",
    "f(x)",
    "f(x,y)",
    "Derivative(f(x,y),x)",
    "Derivative(f(x),x)",
    "x+Symbol('n',integer=True)",
    "Symbol('n',integer=True)+Symbol('m',integer=True)",
    "Integral(x,(x,0,y))",
    "1",
):
    CASES.append(("requires_partial", [E(expression)], {}))
CASES.append(("requires_partial", [None], {}))
CASES.append(("requires_partial", [MM("[[x,y]]")], {}))
CASES.append(("requires_partial", [MM("[[x,1]]")], {}))
