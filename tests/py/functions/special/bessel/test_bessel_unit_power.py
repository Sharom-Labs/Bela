"""Huge negative orders use Python's unit-base integer-power protocol."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

# Digits that SymPy gets wrong.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")


@pytest.mark.parametrize(
    "order", ["2**64+1", "-(2**64+1)", "2**64", "-(2**64)", "17", "-17"]
)
@pytest.mark.parametrize("argument", ["1", "-1", "0"])
@pytest.mark.parametrize(
    "form",
    [
        "bessely({n},{z}).evalf(2)",
        "Ge(bessely({n},{z}),0)",
        "Abs(bessely({n},{z}))",
        "besselj({n},{z}).evalf(2)",
    ],
)
def test_bessel_unit_power(order, argument, form):
    source = form.format(n=order, z=argument)

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = run(sympy)
    if expected[0] == "ok":
        expected = tuple(adopted_expected(DIGIT_ADOPTIONS, source, list(expected)))
    assert run(sympy_bela) == expected, source
