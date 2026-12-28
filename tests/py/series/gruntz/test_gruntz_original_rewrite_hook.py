"""Gruntz calls original rewrite hooks before rebuilding changed arguments."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "function", ["sinh", "cosh", "tanh", "coth", "sech", "csch", "sin", "cos", "tan"]
)
@pytest.mark.parametrize("inverse", ["acsc", "asec", "asin"])
def test_limitinf_original_rewrite_hook(function, inverse, sympy_reference):
    def run(module):
        x, z = module.symbols("x z")
        e = (1 + 1 / x) * getattr(module, function)(getattr(module, inverse)(z))
        limitinf = import_module(module.__name__ + ".series.gruntz").limitinf
        return module.srepr(limitinf(e, x))

    expected = sympy_reference.expected_value(
        (
            "test_limitinf_original_rewrite_hook",
            function,
            inverse,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("function", ["sinh", "cosh", "tanh", "coth", "sech", "csch"])
@pytest.mark.parametrize("direction", ["+", "-", "+-"])
def test_limit_original_rewrite_hook(function, direction, sympy_reference):
    def run(module):
        x, z = module.symbols("x z")
        e = getattr(module, function)(module.acsc(z)) * module.uppergamma(
            module.Piecewise((0, module.Le(x, x)), (1, True)), 2
        )
        return module.srepr(module.limit(e, x, 0, dir=direction))

    def value(text):
        z = sympy_bela.Symbol("z")
        e = sympy_bela.sympify(text)
        assert e.free_symbols == {z}
        return complex(e.subs(z, sympy_bela.Rational(5, 2)))

    expected = sympy_reference.expected_value(
        (
            "test_limit_original_rewrite_hook",
            function,
            direction,
        ),
        lambda: run(sympy),
    )
    # The branch is chosen before the hook runs, so the form is simpler.
    assert abs(value(run(sympy_bela)) - value(expected)) < 1e-12
