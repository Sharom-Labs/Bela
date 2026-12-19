"""Inverse-created infinities are not finite linear-system coefficients."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("source", ["exp(a*x**2)", "exp(a*x)", "exp(a)"])
def test_exponential_zero_system_keeps_original_equation(source):
    for module in [sympy, sympy_bela]:
        a, x = module.symbols("a x")
        expression = eval(source, {"exp": module.exp, "a": a, "x": x})
        assert module.solve([expression], dict=True, exclude=(x,)) == []
        assert module.solve([expression], a, dict=True) == []


def test_finite_inverse_target_still_solves():
    for module in [sympy, sympy_bela]:
        a = module.Symbol("a")
        assert module.solve([module.exp(a) - 2], a, dict=True) == [{a: module.log(2)}]


def test_gaussian_parameter_exception_is_reintegrated():
    for module in [sympy, sympy_bela]:
        heurisch = import_module(f"{module.__name__}.integrals.heurisch")
        a, x = module.symbols("a x")
        integrand = module.exp(-a * x**2)
        result = heurisch.heurisch_wrapper(integrand, x, hints=[])
        expected = module.Piecewise(
            (
                module.sqrt(module.pi)
                * module.erf(module.sqrt(a) * x)
                / (2 * module.sqrt(a)),
                module.Ne(a, 0),
            ),
            (x, True),
        )
        assert result == expected
        assert result.subs(a, 0) == x
        assert integrand.subs(a, 0) == 1
        assert module.simplify(result.subs(a, 1).diff(x) - integrand.subs(a, 1)) == 0
