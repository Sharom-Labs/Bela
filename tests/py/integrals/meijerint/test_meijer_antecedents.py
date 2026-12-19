"""Definite Meijer-G integration keeps SymPy's convergence conditions:
``_check_antecedents_1``/``_check_antecedents`` build them case by case
and ``_condsimp`` simplifies them with its rule table (so ``Abs(arg(a)) <
pi`` or ``Ne(1/a, 0)`` collapse to True), against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public

CASES = [
    # _condsimp rules 6/7 decide the single-G strip
    "integrate(1/(x**2/2 + y**2/2 + 1)**2, (x, -oo, oo))",
    "integrate(1/(x**2 + y**2 + 1), (x, 0, oo))",
    "integrate(1/(x**2 + y**2 + 1)**2, (x, 0, oo))",
    "integrate(1/(x**2 + a), (x, 0, oo))",
    "integrate(1/(x**2 + a)**3, (x, -oo, oo))",
    "integrate(1/(x**4 + a), (x, 0, oo))",
    "integrate(x/(x**2 + a)**2, (x, 0, oo))",
    "integrate(1/(x**2 + p), (x, 0, oo))",
    # strip and contour cases of one G function
    "integrate(exp(a*x)/(a*x + 1), (x, 0, oo))",
    "integrate(x**(b - 1)*exp(-a*x), (x, 0, oo))",
    "integrate(sin(a*x)/x, (x, 0, oo))",
    "integrate(exp(-x**2)*cos(a*x), (x, 0, oo))",
    "integrate(exp(-a*x**2), (x, -oo, oo))",
    # two G functions (Prudnikov 2.24.1 and Luke's cases)
    "integrate(besselj(0, x)*exp(-a*x), (x, 0, oo))",
    "integrate(exp(-a*x)*sin(x), (x, 0, oo))",
    "integrate(cos(a*x)/(x**2 + 1), (x, 0, oo))",
    "integrate(besselj(1, x)/x, (x, 0, oo))",
    "integrate(x*exp(-x**2)*besselj(0, a*x), (x, 0, oo))",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        p=M.Symbol("p", positive=True),
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_meijer_antecedents(src, sympy_reference):
    expected = sympy_reference.expected(src, lambda: run(sympy, src))
    actual = run(sympy_bela, src)
    # docs/known-differences/mellin-conditions-drop-the-argument-bound.md
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_antecedents", src), expected, actual
    )
    assert actual == expected
