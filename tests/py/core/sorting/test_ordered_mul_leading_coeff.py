"""``Mul.as_coeff_Mul`` looks only at ``args[0]``: ``AccumBounds(-1, 1)*nan``
(``Mul(self, other, evaluate=False)``) has no coefficient, so ``Add``
keeps it as a term instead of reading ``nan`` as its coefficient."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(AccumBounds(-1, 1)*nan).as_coeff_Mul()",
    "(AccumBounds(-1, 1)*nan).as_coeff_Mul(rational=True)",
    "(AccumBounds(-1, 1)*nan).as_coeff_mul()",
    "Add(x, re(AccumBounds(-1, 1)*zoo)).args",
    "(x + AccumBounds(-1, 1)*zoo).as_real_imag()",
    "((sign(sqrt(x)) + sin(oo)*(Float('-2.5')*zoo))/2).as_real_imag()",
    "x + AccumBounds(-1, 1)*nan",
    "x + AccumBounds(-1, 1)*nan + AccumBounds(-1, 1)*nan",
    "2*(AccumBounds(-1, 1)*nan)",
    "Mul(Rational(1, 2), x, evaluate=False).as_coeff_Mul()",
    "Mul(x, Rational(1, 2), evaluate=False).as_coeff_Mul()",
    "x + Mul(x, Rational(1, 2), evaluate=False)",
]


@pytest.mark.parametrize("source", CASES)
def test_ordered_mul_coefficient(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", str(eval(source, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_ordered_mul_coefficient", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
