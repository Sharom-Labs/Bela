"""erfc's asymptotic test squares an integer before float conversion."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "Float('1e153')",
        "Float('1e154')",
        "Float('1e155')",
        "Float('-1e155')",
        "Float('2e10')",
        "Float('1e155',60)",
        "exp(exp(Float('3.14159',5)+10))",
        "erfi(25)",
        "oo",
        "-oo",
        "nan",
        "0",
        "1",
    ],
)
@pytest.mark.parametrize("form", ["erfc({a})", "exp(erfc({a}))", "erfc({a}).evalf(2)"])
def test_erfc_integer_square_conversion(argument, form):
    source = form.format(a=argument)

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
