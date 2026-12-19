"""Core class-specific shapes remain reference-equivalent through both adapters."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "Add.as_coeff_Add(x + 2, rational=True, deps=(x,))",
    "Mul.as_coeff_Mul(-oo*x, rational=True)",
    "Number.as_coeff_mul(Float('-2.5'), rational=True)",
    "Number.as_coeff_mul(Float('-2.5'), rational=False)",
    "Number.as_coeff_Add(Float('-2.5'), rational=True)",
    "Rational.as_content_primitive(Rational(-2, 3), radical=True, clear=False)",
    "Pow.inverse(exp(x), argindex=-10)",
    "Pow.inverse(x**y)",
    "Expr.extract_additively(2*A*B + 3*B*A, A*B)",
    "Expr.extract_additively(2*A*B + 3*B*A, B*A)",
    "Expr.extract_additively(2*A*B + 3*B*A, 3*A*B)",
    "Expr.extract_additively(2*x + 3*y + 4, x + 2)",
    "Basic.as_content_primitive(Tuple(x, y))",
    "Expr.as_coeff_Add(2*x + 1)",
    "Expr.as_coeff_Mul(2*x)",
    "Float.floor(Float('-2.5'))",
    "Float.ceiling(Float('-2.5'))",
    "Add.as_numer_denom(1/x + 1/y)",
    "Mul.as_real_imag(x*y, deep=False)",
]


def result(lib, case):
    ns = {k: getattr(lib, k) for k in lib.__all__}
    ns.update(zip("xy", lib.symbols("x y")))
    ns.update(zip("AB", lib.symbols("A B", commutative=False)))
    value = eval(case, ns)
    return str(value), type(value).__name__


@pytest.mark.parametrize("case", CASES)
def test_core_shape(case):
    assert result(sympy_bela, case) == result(sympy, case)
