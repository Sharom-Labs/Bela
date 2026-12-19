"""Quadrature scratch and node caches must not retain sampled values."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("digits", [15, 30])
@pytest.mark.parametrize(
    "source",
    [
        "Integral(sin(x), (x, 0, 1))",
        "Integral(sqrt(2)*x + sin(x), (x, 0, 1))",
        "Integral(x**2 + 2*x + 1, (x, 3, -1))",
        "Integral(exp(-x), (x, 0, oo))",
        "Integral(sin(x) + I*cos(x), (x, 0, 1))",
    ],
)
def test_quadrature_reuses_only_structural_analysis(source, digits):
    def run(module):
        expression = eval(source, {**vars(module), "x": module.Symbol("x")})
        # Construction-cache clearing, as in SymPy, must neither invalidate
        # immutable numerical tables nor retain sampled substitution values.
        first = module.srepr(expression.evalf(digits))
        importlib.import_module(module.__name__ + ".core.cache").clear_cache()
        second = module.srepr(expression.evalf(digits))
        return first, second

    assert run(sympy_bela) == run(sympy)
