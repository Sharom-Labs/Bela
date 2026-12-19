"""Conditional Heaviside G arguments retain their polar continuation sheet."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "x+y",
        "y-x",
        "x-y",
        "-x-y",
        "x+2",
        "2-x",
        "x-2",
        "-2-x",
    ],
)
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_heaviside_polar_scale(argument, method, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            value = module.Heaviside(eval(argument, ns))
            f = (
                module.integrate
                if method == "integrate"
                else importlib.import_module(
                    module.__name__ + ".integrals.meijerint"
                ).meijerint_indefinite
            )
            return "ok", module.srepr(f(value, ns["x"]))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_heaviside_polar_scale",
            argument,
            method,
        ),
        lambda: outcome(sympy),
    )
    actual = outcome(sympy_bela)
    # docs/known-differences/definite-integrals-jump-between-the-ends.md: SymPy's
    # Piecewise is wrong where the argument and the step are of opposite sign.
    expected = verified_sympy_bugs.replaced(
        ("test_heaviside_polar_scale", argument, method), expected, actual
    )
    assert actual == expected
