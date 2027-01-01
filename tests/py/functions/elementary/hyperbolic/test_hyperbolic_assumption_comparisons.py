"""Cosh assumption handlers construct relations, including their validation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "x+zoo",
        "r*zoo",
        "x+oo",
        "x+I*oo",
        "x+I*pi",
        "x+I*pi/2",
        "0",
        "I*pi",
        "r",
        "I*r",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "cosh({a}).is_positive",
        "cosh({a}).is_nonnegative",
        "sech({a}).is_extended_real",
        "bessely(0,cosh({a}))",
        "0/sech({a})",
    ],
)
def test_hyperbolic_assumption_comparisons(argument, operation):
    source = operation.format(a=argument)

    def run(module):
        namespace = public(module)
        namespace.update(x=module.Symbol("x"), r=module.Symbol("r", real=True))
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = run(sympy)
    if expected == ("TypeError", "Invalid NaN comparison"):
        # cosh(x + I*oo) has no value, but asking about it need not be an error.
        actual = run(sympy_bela)
        assert (
            actual in (expected, "None", "Integer(0)")
            or "nan" in actual
            or "oo" in actual
        )
        return
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected
