"""Class flags (``is_*``) of engine values, side by side with live SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FLAGS = [
    "is_Add", "is_AlgebraicNumber", "is_Atom", "is_Derivative", "is_Dummy",
    "is_Equality", "is_Float", "is_Function", "is_Indexed", "is_Integer",
    "is_MatAdd", "is_MatMul", "is_Matrix", "is_Mul", "is_Not", "is_Number",
    "is_NumberSymbol", "is_Order", "is_Piecewise", "is_Point", "is_Poly",
    "is_Pow", "is_Rational", "is_Relational", "is_Symbol", "is_Vector", "is_Wild",
]  # fmt: skip

EXPRS = [
    "x", "x + 1", "2*x", "x**2", "sin(x)", "Integer(3)", "Rational(1, 2)",
    "Float(1.5)", "pi", "Eq(x, 1)", "x < 1", "Dummy('d')", "Wild('w')",
    "Derivative(x**2, x)", "Piecewise((x, x > 0), (0, True))", "S.Zero", "S.Half",
    "MatrixSymbol('M', 2, 2)", "Not(x)", "Order(x)",
]  # fmt: skip


def build(top, text):
    ns = {name: getattr(top, name) for name in dir(top) if not name.startswith("_")}
    ns["x"] = top.Symbol("x")
    return eval(text, ns)


@pytest.mark.parametrize("text", EXPRS)
def test_class_flags_match_sympy(text):
    expected = {f: getattr(build(sympy, text), f) for f in FLAGS}
    e = build(sympy_bela, text)
    got = {f: getattr(e, f) for f in FLAGS}
    assert got == expected
