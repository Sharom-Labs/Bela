"""Unrecognized Mellin hypergeometric parameters remain valid series."""

import module_namespace
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public
from reference_cache import source_digest


@pytest.mark.parametrize("function", ["sin", "cos", "sinh", "cosh"])
@pytest.mark.parametrize("exponent", [2, 3, 4, 5, -1])
@pytest.mark.parametrize("options", [{}, {"meijerg": True}])
def test_meijer_monomial_trig(function, exponent, options, sympy_reference):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        integrand = ns[function](x**exponent)
        return module.srepr(module.integrate(integrand, x, **options))

    expected = sympy_reference.expected(
        [["monomial", function, exponent, options], source_digest(module_namespace)],
        lambda: run(sympy),
    )
    actual = run(sympy_bela)
    if options:
        assert actual == expected
    else:
        x = sympy_bela.Symbol("x")
        integrand = getattr(sympy_bela, function)(x**exponent)
        assert_same_or_as_good(integrand, x, actual, expected)


@pytest.mark.parametrize("function", ["sin", "cos", "sinh", "cosh"])
@pytest.mark.parametrize("assumptions", [{}, {"rational": True}, {"real": True}])
@pytest.mark.parametrize("options", [{}, {"meijerg": True}])
def test_meijer_weighted_trig(function, assumptions, options, sympy_reference):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        n = module.Symbol("n", **assumptions)
        integrand = x**n * ns[function](x)
        return module.srepr(module.integrate(integrand, x, **options))

    expected = sympy_reference.expected(
        [["weighted", function, assumptions, options], source_digest(module_namespace)],
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
