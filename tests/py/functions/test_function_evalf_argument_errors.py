"""Function._eval_evalf catches argument conversion, not mpmath call, errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "erfinv(I)",
        "erfinv(-I)",
        "erfinv(Rational(3,2))",
        "erfinv(Rational(1,2))",
    ],
)
@pytest.mark.parametrize(
    "function",
    [
        "{a}",
        "erf(({a}**3)**Rational(1,3))",
        "erfi({a}**3)",
        "gamma({a}**3)",
        "besseli(2,{a}**3)",
    ],
)
def test_function_evalf_argument_errors(argument, function):
    source = f"({function.format(a=argument)}).evalf(18)"

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    expected = run(sympy)
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected
