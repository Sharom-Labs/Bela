"""Function._eval_evalf does not swallow errors raised by mpmath calls."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["gamma", "loggamma", "factorial", "zeta"])
@pytest.mark.parametrize(
    "argument",
    [
        "Float('-1.0')",
        "Float('-2.0',60)",
        "Float('0.0')",
        "Float('1.0',5)",
        "Float('0.5')",
        "-1",
        "0",
        "1",
        "-oo",
        "oo",
        "zoo",
        "nan",
    ],
)
@pytest.mark.parametrize(
    "operation", ["{e}", "({e}).evalf()", "({e}).is_extended_real"]
)
def test_gamma_numeric_poles(function, argument, operation):
    source = operation.format(e=f"{function}({argument})")

    def run(module):
        ns = public(module)
        try:
            value = eval(source, ns)
            return (
                value
                if value is None or isinstance(value, bool)
                else module.srepr(value)
            )
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = (
        None
        if function in ("gamma", "factorial")
        and argument == "-oo"
        and operation == "({e}).is_extended_real"
        else run(sympy)
    )
    assert run(sympy_bela) == expected
