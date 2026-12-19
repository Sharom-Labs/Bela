"""Do not extract signed rational bases using an absolute-value multiplicity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "base",
    [
        "-3",
        "-2",
        "-1",
        "0",
        "1",
        "2",
        "3",
        "Rational(1,2)",
        "Rational(-1,2)",
        "Rational(-2,3)",
    ],
)
@pytest.mark.parametrize(
    "argument",
    [
        "-8",
        "-2",
        "-1",
        "0",
        "1",
        "2",
        "8",
        "Rational(2,3)",
        "Rational(-2,3)",
    ],
)
@pytest.mark.parametrize("operation", ["{e}", "Gt(0,{e})"])
def test_log_base_factor_validation(base, argument, operation):
    source = operation.format(e=f"log({argument},{base})")

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)
