"""nsimplify and mpmath's identify against SymPy and mpmath."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # from sympy/simplify/tests/test_simplify.py::test_nsimplify
    "nsimplify(sqrt(atan(1, evaluate=False))*(2 + I), [pi])",
    "nsimplify(2 + exp(2*atan(Rational(1, 4))*I))",
    "nsimplify(x**0.0)",
    "nsimplify(1e-42, rational=True)",
    "nsimplify(-oo)",
    "nsimplify(oo)",
    "nsimplify(oo + x)",
    "nsimplify(pi.evalf(100)*x, rational_conversion='exact')",
    # the docstring
    "nsimplify(4/(1+sqrt(5)), [GoldenRatio])",
    "nsimplify((1/(exp(3*pi*I/5)+1)))",
    "nsimplify(I**I, [pi])",
    "nsimplify(0.333333333333333, rational=True)",
    # more
    "nsimplify(sqrt(2) + 0.0)",
    "nsimplify(1.4142135623731)",
    "nsimplify(1.4142135623731, rational=True)",
    "nsimplify(1.4142135623731, rational=False)",
    "nsimplify(0.618033988749895)",
    "nsimplify(2.718281828459045)",
    "nsimplify(2.718281828459045, [E])",
    "nsimplify(3.14159265358979, [pi])",
    "nsimplify(1.5*pi, [pi])",
    "nsimplify(-1.5*pi, [pi])",
    "nsimplify(exp(Rational(1, 3)))",
    "nsimplify(log(Rational(5, 2)))",
    "nsimplify(sqrt(2)*x + 0.5)",
    "nsimplify(0.1 + 0.2*I)",
    "nsimplify(1.25*I)",
    "nsimplify(sqrt(3)/2 + I/2)",
    "nsimplify(cos(pi/12))",
    "nsimplify(Float('0.5', 3))",
    "nsimplify(Float('1.73205080756887729352744634151', 30))",
    "nsimplify(0.1234567)",
    "nsimplify(1e10)",
    "nsimplify(123456.789)",
    "nsimplify(Rational(1, 3))",
    "nsimplify(sqrt(2))",
    "nsimplify(1 + sqrt(2)*0.5)",
    "nsimplify(1.0/3, rational=False)",
    "nsimplify(0.3, tolerance=0.1)",
    "nsimplify(2**Rational(1, 3)*3.0)",
    (
        "nsimplify(1/(1 - (-1)**Rational(2, 3) - (-1)**Rational(1, 3)) "
        "+ 1/(1 + (-1)**Rational(2, 3) + (-1)**Rational(1, 3)))"
    ),
    "Float(0.5).nsimplify()",
    "(pi*1.0).nsimplify([pi])",
    # simplify(rational=True) rationalizes Floats; rational=None restores them
    "simplify(0.5*x + 0.25*x, rational=True)",
    "simplify(0.5*x + 0.25*x, rational=None)",
    "simplify(x**2.0 - 1.5*x, rational=None)",
    "simplify(x**0.5*2.5 + y, rational=None)",
    "simplify((x**2 - 1.0)/(x - 1.0), rational=True)",
    "simplify((x**2 - 1.0)/(x - 1.0), rational=None)",
    "simplify(sqrt(2)*1.5 + x/3.0, rational=None)",
    "simplify(0.3333333333333*x + x/3, rational=True)",
    "simplify(1.0/(x + 2.0) + 0.1, rational=None)",
    "simplify(log(2.0*x) + 1.2, rational=None)",
    "simplify(log(2.0*x) + 1.2, rational=True)",
    "simplify(Abs(0.5*x)*2, rational=None)",
    "simplify(1.0, rational=None)",
    "simplify(x**2.5*y**1.5/(x*y), rational=None)",
    "simplify(0.5*x**2 + x*y/2.0 + 3.25, rational=None)",
    "simplify(gamma(2.5*x), rational=None)",
    "simplify((1.5*x + 3)/(0.5*x + 1), rational=None)",
    "simplify(2.0**x*4.0, rational=None)",
    "simplify(x/(x + 1.0e-8), rational=None)",
    "(0.5*x + x/2).simplify(rational=True)",
    "nsimplify(33.33, tolerance=10, rational=True)",
]


def namespace(M):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"})
    return ns


def run(M, c):
    try:
        return M.srepr(eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
