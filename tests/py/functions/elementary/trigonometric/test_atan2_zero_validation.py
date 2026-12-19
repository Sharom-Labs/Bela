"""atan2(0, x) constructs and validates its Piecewise conditions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("zero", ["0", "Float(0)", 'Float("-0.0",30)'])
@pytest.mark.parametrize(
    "x",
    [
        "nan",
        "zoo",
        "oo",
        "-oo",
        "I",
        "-I",
        "2*I",
        "1+I",
        "-1+I",
        "0",
        "sin(1)",
        "x",
    ],
)
def test_atan2_zero_validation(zero, x):
    source = f"atan2({zero},{x})"

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    expected = run(sympy)
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected
