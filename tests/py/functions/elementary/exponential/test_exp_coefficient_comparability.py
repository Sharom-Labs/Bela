"""exp's Mul scan must use Expr.is_comparable, including numeric failures."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "term",
    [
        "lowergamma(0,-1)",
        "uppergamma(-oo,1)",
        "polygamma(zoo,1)",
        "besselj(nan,1)",
        "besselj(0,nan)",
        "legendre(nan,0)",
        "exp_polar(0)",
        "sqrt(2)",
        "pi",
        "log(3)",
        "x",
    ],
)
@pytest.mark.parametrize("coefficient", ["-1", "2", "Rational(1,2)"])
@pytest.mark.parametrize("function", ["exp", "sin", "cos"])
def test_coefficient_comparability(term, coefficient, function):
    source = f"{function}({coefficient}*({term}))"

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
