"""Slater's residue-series sign carries a polar continuation sheet."""

import module_namespace
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public
from reference_cache import source_digest


@pytest.mark.parametrize(
    "expression",
    [
        "sqrt(1-x**Rational(3,2))",
        "sqrt(1+x**Rational(3,2))",
        "(1+x**y)**Rational(3,2)",
        "(1-x**y)**Rational(3,2)",
        "elliptic_k(x**2)",
        "elliptic_k(-x**2)",
        "elliptic_e(x**2)",
        "elliptic_e(-x**2)",
        "acsc(x**2)",
        "asec(x**2)",
        "asin(x**2)",
        "elliptic_k(1/x)",
        "root(1-x**2,y)",
    ],
)
@pytest.mark.parametrize("assumptions", [{}, {"real": True}, {"positive": True}])
@pytest.mark.parametrize("forced", [False, True])
def test_slater_retained_hyper_polar_sign(
    expression, assumptions, forced, sympy_reference
):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x", **assumptions), y=module.Symbol("y"))
        options = {"meijerg": True} if forced else {}
        return module.srepr(module.integrate(eval(expression, ns), ns["x"], **options))

    expected = sympy_reference.expected(
        [[expression, assumptions, forced], source_digest(module_namespace)],
        lambda: run(sympy),
    )
    actual = run(sympy_bela)
    if forced:
        assert actual == expected
    else:
        ns = public(sympy_bela)
        ns.update(x=sympy_bela.Symbol("x", **assumptions), y=sympy_bela.Symbol("y"))
        assert_same_or_as_good(eval(expression, ns), ns["x"], actual, expected)
