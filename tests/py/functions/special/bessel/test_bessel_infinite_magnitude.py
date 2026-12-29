"""Infinite Bessel arguments reach hypergeometric precision dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize("function", ["besselj", "besseli"])
@pytest.mark.parametrize("order", ["0", "Rational(1,3)", "airyai(2)"])
@pytest.mark.parametrize(
    "argument", ["oo", "-oo", "I*oo", "-I*oo", "nan", "zoo", "2", "2*I"]
)
@pytest.mark.parametrize("operation", ["({b}).evalf(2)", "Gt(x,{b})"])
def test_bessel_infinite_magnitude(function, order, argument, operation):
    source = operation.format(b=f"{function}({order},{argument})")

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = run(sympy)
    for _ in range(2):
        assert same_unless_numeric_failure(
            run(sympy_bela), expected, evaluated="evalf" in operation
        )
