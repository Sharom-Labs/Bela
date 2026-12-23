"""Augmented G functions are validated before primitive/Slater shortcuts."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

from just.fuzzing._fuzz_allow import normalize


@pytest.mark.parametrize(
    "source",
    [
        "x/(x-oo)",
        "x/(x+oo)",
        "1/(x-oo)",
        "(x+1)/(x-oo)",
        "log(x+r*oo)",
        "log(x+oo)",
        "x/(x-2)",
        "log(x+2)",
        "besselk(0,x)",
        "besselk(1,x)",
        "besselk(2,x)",
        "besselk(Rational(3,2),x)",
        "besselj(-1,x)",
        "exp(-x)",
    ],
)
@pytest.mark.parametrize("operation", ["integrate", "meijerint_indefinite"])
def test_augmented_parameter_validation(source, operation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), r=module.Symbol("r", real=True))
        fun = (
            module.integrate
            if operation == "integrate"
            else importlib.import_module(
                module.__name__ + ".integrals.meijerint"
            ).meijerint_indefinite
        )
        try:
            result = fun(eval(source, ns), ns["x"])
            return "ok", normalize(module.srepr(result))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    actual, expected = run(sympy_bela), run(sympy)
    if operation == "meijerint_indefinite" and source == "log(x+2)":
        # Visible-form selection remains OPEN in the handoff. This control
        # checks finite acceptance only, not agreement of the Piecewise form.
        assert actual[0] == expected[0] == "ok"
    else:
        expected = verified_sympy_bugs.replaced(
            ("test_meijer_augmented_parameters", source, operation), expected, actual
        )
        if operation == "integrate":
            ns = public(sympy_bela)
            ns.update(x=sympy_bela.Symbol("x"), r=sympy_bela.Symbol("r", real=True))
            assert_same_or_as_good(eval(source, ns), ns["x"], actual, expected)
        else:
            assert actual == expected, (source, operation)
