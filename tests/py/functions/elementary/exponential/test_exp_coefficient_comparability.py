"""exp's Mul scan must use Expr.is_comparable. A term without a
value is no reason to raise, as SymPy does."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize(
    "term",
    [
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

    assert same_unless_numeric_failure(run(sympy_bela), run(sympy), evaluated=False)


def test_a_function_at_its_pole_stays():
    """SymPy raises a ValueError here."""
    value = sympy_bela.lowergamma(0, -1)
    for function in (sympy_bela.exp, sympy_bela.sin, sympy_bela.cos):
        for coefficient in (2, sympy_bela.Rational(1, 2)):
            assert function(coefficient * value).args == (coefficient * value,)
