"""Polar trig scales must not become Abs(scale) during hyperexpansion."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good


@pytest.mark.parametrize("function", ["sin", "cos", "sinh", "cosh"])
@pytest.mark.parametrize("offset", [1, -1])
@pytest.mark.parametrize("positive", [True, False])
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_polar_trig_scale(function, offset, positive, method, sympy_reference):
    def outcome(module):
        x = module.Symbol("x")
        p = module.Symbol("p", positive=True) if positive else module.Symbol("p")
        expr = getattr(module, function)((offset - p) * (x + 1))
        try:
            f = (
                module.integrate
                if method == "integrate"
                else importlib.import_module(
                    module.__name__ + ".integrals.meijerint"
                ).meijerint_indefinite
            )
            return "ok", module.srepr(f(expr, x))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_polar_trig_scale",
            function,
            offset,
            positive,
            method,
        ),
        lambda: outcome(sympy),
    )
    actual = outcome(sympy_bela)
    if method == "integrate":
        x = sympy_bela.Symbol("x")
        p = sympy_bela.Symbol("p", positive=True if positive else None)
        integrand = getattr(sympy_bela, function)((offset - p) * (x + 1))
        assert_same_or_as_good(integrand, x, actual, expected)
    else:
        assert actual == expected
