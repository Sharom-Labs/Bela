"""evalf of infinite hypergeometric sums (`hypsum`) and of a two-argument
log, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(1/factorial(k), (k, 0, oo)).evalf()",
    "Sum(1/factorial(k), (k, 0, oo)).evalf(30)",
    "Sum(2**k/factorial(k), (k, 1, oo)).evalf()",
    "Sum(k/3**k, (k, 0, oo)).evalf()",
    "Sum((-1)**k/factorial(2*k), (k, 0, oo)).evalf(25)",
    "Sum(Rational(1, 2)**k/(k + 1), (k, 0, oo)).evalf()",
    "Sum(1/(2**k*factorial(k)), (k, 3, oo)).evalf()",
    "Sum(k**2/2**k, (k, 0, oo)).evalf()",
    "Sum(k, (k, 0, oo)).evalf()",
    "Sum(2**k, (k, 0, oo)).evalf()",
    "Sum(factorial(k), (k, 0, oo)).evalf()",
    "Sum(1/k, (k, 1, oo)).evalf()",
    "Sum((0.5*k**3)/(k**4 + 1), (k, 0, oo)).evalf()",
    "bell(m).rewrite(Sum).evalf(subs={m: 7})",
    "bell(m).rewrite(Sum).evalf(subs={m: 42})",
    "exp(-1)*Sum(k**13/factorial(k), (k, 0, oo)).evalf()",
    "log(100, 10, evaluate=False).evalf(15)",
    "log(x, 10, evaluate=False).evalf(subs={x: 1000})",
    "(lambda n: Product(1 - S.Half**2/n**2, (n, 1, oo)).n(5))(Symbol('n', integer=True))",
    "(lambda n: Product(x, (n, 1, 3)).evalf())(Symbol('n', integer=True))",
    "FiniteSet(x, Symbol('y')).evalf(subs={x: 1, Symbol('y'): 2})",
    "Interval(x, Symbol('y')).evalf(3, subs={x: S(1)/3, Symbol('y'): 2})",
    "FiniteSet(pi, x).n(3)",
]


def run(M, c):
    ns = public(M)
    ns.update(
        k=M.Symbol("k", integer=True),
        m=M.Symbol("m", integer=True, nonnegative=True),
        x=M.Symbol("x"),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
