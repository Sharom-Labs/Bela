"""Trigonometric integrals at nonfinite arguments: SymPy's values, and no
error where the magnitude is undefined in mpmath's complex Taylor kernel."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize(
    "function,argument",
    [
        (f, a)
        for f in ["Ci", "Si", "Chi", "Shi"]
        for a in ["I*oo", "-I*oo", "oo", "-oo", "nan", "0", "I", "-I"]
    ],
)
def test_trigint_nonfinite_magnitude(function, argument):
    def run(module):
        try:
            value = getattr(module, function)(eval(argument, public(module)))
            return "ok", module.srepr(value.evalf())
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert same_unless_numeric_failure(run(sympy_bela), run(sympy), evaluated=True), (
        function,
        argument,
    )


@pytest.mark.parametrize(
    "source",
    [
        "Ci((-oo)**Rational(3,2))",
        "besseli(Ci(harmonic(-oo)),0)",
    ],
)
def test_trigint_magnitude_printing(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert same_unless_numeric_failure(run(sympy_bela), run(sympy), evaluated=False), (
        source
    )
