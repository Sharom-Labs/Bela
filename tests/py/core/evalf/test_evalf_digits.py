"""Last-digit agreement of evalf with SymPy where the arithmetic order or
the mpmath routine matters: Float multinomial expansion (in SymPy's
multinomial_coefficients order) and Hurwitz zeta (mpmath.zeta)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(x/atanh(Float('-2.5'))**4).evalf(50)",
    "(atanh(Float('-2.5'))**(-4))._eval_evalf(169)",
    "expand((Float(1.1) + Float(2.3)*I)**5)",
    "expand((Float(1.1) + Float(2.3)*x + Float(0.7)*y)**4)",
    "expand((Float(0.3) + x + y + z)**3)",
    "zeta(Rational(-3, 4), 2)._eval_evalf(53)",
    "zeta(Rational(-3, 4), 2)._eval_evalf(169)",
    "(x**zeta(Rational(-3, 4), 2)).evalf(50)",
    "zeta(Rational(1, 2), 3).evalf(30)",
    "zeta(2 + I, Rational(1, 3)).evalf(20)",
    "zeta(oo, 2).evalf()",
    "zeta(1, 2).evalf()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"))
    return M.srepr(eval(src, ns))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
