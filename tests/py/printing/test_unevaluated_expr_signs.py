"""Held expressions must not lose signs when rendered as sum terms (#29400)."""

from fractions import Fraction

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.precedence import PRECEDENCE, precedence


def test_UnevaluatedExpr():
    # SymPy master's test_str.py::test_UnevaluatedExpr (#29400).
    UnevaluatedExpr, symbols = sympy_bela.UnevaluatedExpr, sympy_bela.symbols
    a, b = symbols("a b")
    expr1 = 2 * UnevaluatedExpr(a + b)
    assert str(expr1) == "2*(a + b)"

    x = symbols("x")
    ue1 = UnevaluatedExpr(-2 * x**2 - 9 * x + 5)
    assert str(1 + ue1) == "1 + (-2*x**2 - 9*x + 5)"
    assert str(1 - ue1) == "1 - (-2*x**2 - 9*x + 5)"

    ue2 = UnevaluatedExpr(-2 * x**2 + 3 * x + 2)
    ue3 = UnevaluatedExpr(-5 * x**2 + 6 * x - 7)
    assert str(ue2 + ue3) == "(-5*x**2 + 6*x - 7) + (-2*x**2 + 3*x + 2)"
    assert str(ue2 - ue3) == "-(-5*x**2 + 6*x - 7) + (-2*x**2 + 3*x + 2)"

    u = UnevaluatedExpr(2)
    assert str(u) == "2"
    assert str(-u) == "-2"
    assert str(2 * u) == "2*2"
    assert str(-2 * u) == "-2*2"
    assert str(x**2 * u) == "x**2*2"
    assert str(-(x**2) * u) == "-x**2*2"

    u = UnevaluatedExpr(-2)
    assert str(u) == "-2"
    assert str(-u) == "-(-2)"
    assert str(2 * u) == "2*(-2)"
    assert str(-2 * u) == "-2*(-2)"
    assert str(x**2 * u) == "x**2*(-2)"
    assert str(-(x**2) * u) == "-x**2*(-2)"

    u = UnevaluatedExpr(x)
    assert str(u) == "x"
    assert str(-u) == "-x"
    assert str(2 * u) == "2*x"
    assert str(-2 * u) == "-2*x"
    assert str(x**2 * u) == "x**2*x"
    assert str(-(x**2) * u) == "-x**2*x"

    u = UnevaluatedExpr(-x)
    assert str(u) == "-x"
    assert str(-u) == "-(-x)"
    assert str(2 * u) == "2*(-x)"
    assert str(-2 * u) == "-2*(-x)"
    assert str(x**2 * u) == "x**2*(-x)"
    assert str(-(x**2) * u) == "-x**2*(-x)"

    u = UnevaluatedExpr(x**2)
    assert str(u) == "x**2"
    assert str(-u) == "-x**2"
    assert str(2 * u) == "2*x**2"
    assert str(-2 * u) == "-2*x**2"
    assert str(x**2 * u) == "x**2*x**2"
    assert str(-(x**2) * u) == "-x**2*x**2"

    u = UnevaluatedExpr(-(x**2))
    assert str(u) == "-x**2"
    assert str(-u) == "-(-x**2)"
    assert str(2 * u) == "2*(-x**2)"
    assert str(-2 * u) == "-2*(-x**2)"
    assert str(x**2 * u) == "x**2*(-x**2)"
    assert str(-(x**2) * u) == "-x**2*(-x**2)"

    u = UnevaluatedExpr(x * (x + 2))
    assert str(u) == "x*(x + 2)"
    assert str(-u) == "-(x*(x + 2))"
    assert str(2 * u) == "2*(x*(x + 2))"
    assert str(-2 * u) == "-2*(x*(x + 2))"
    assert str(x**2 * u) == "x**2*(x*(x + 2))"
    assert str(-(x**2) * u) == "-x**2*(x*(x + 2))"

    u = UnevaluatedExpr(-x * (x + 2))
    assert str(u) == "-x*(x + 2)"
    assert str(-u) == "-(-x*(x + 2))"
    assert str(2 * u) == "2*(-x*(x + 2))"
    assert str(-2 * u) == "-2*(-x*(x + 2))"
    assert str(x**2 * u) == "x**2*(-x*(x + 2))"
    assert str(-(x**2) * u) == "-x**2*(-x*(x + 2))"

    u = UnevaluatedExpr(x + 2)
    assert str(u) == "x + 2"
    assert str(-1 * u) == "-(x + 2)"
    assert str(3 * u) == "3*(x + 2)"
    assert str(-3 * u) == "-3*(x + 2)"
    assert str(x**2 * u) == "x**2*(x + 2)"
    assert str(-(x**2) * u) == "-x**2*(x + 2)"


INNERS = [
    "2",
    "-2",
    "x",
    "-x",
    "x**2",
    "-x**2",
    "x*(x+2)",
    "-x*(x+2)",
    "x+2",
    "-2*x**2-9*x+5",
]
OPERATIONS = ["u", "-u", "2*u", "-2*u", "x**2*u", "-x**2*u", "1+u", "1-u"]


@pytest.mark.parametrize("inner", INNERS)
@pytest.mark.parametrize("operation", OPERATIONS)
def test_rendered_value_has_exact_independent_certificate(inner, operation):
    x = sympy_bela.Symbol("x")
    u = sympy_bela.UnevaluatedExpr(eval(inner, {"x": x}))
    expression = eval(operation, {"x": x, "u": u})
    rendered = str(expression)
    for value in [
        Fraction(-3),
        Fraction(-1, 2),
        Fraction(0),
        Fraction(2, 3),
        Fraction(5),
    ]:
        held_value = eval(inner, {"x": value})
        expected = eval(operation, {"x": value, "u": held_value})
        assert eval(rendered, {"x": value}) == expected, (
            inner,
            operation,
            value,
            rendered,
        )


@pytest.mark.parametrize("inner", INNERS)
def test_held_product_has_multiplication_precedence(inner):
    x = sympy_bela.Symbol("x")
    u = sympy_bela.UnevaluatedExpr(eval(inner, {"x": x}))
    for expression in [-u, 2 * u, -2 * u, x**2 * u, -(x**2) * u]:
        assert precedence(expression) == PRECEDENCE["Mul"]
