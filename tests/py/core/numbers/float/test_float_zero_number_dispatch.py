"""Number operators differ from Add construction for a floating zero."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "zero", ["Float('-0.0',5)", "Float('0.0')", "Float('-0.0',60)", "Integer(0)"]
)
@pytest.mark.parametrize(
    "operation",
    [
        "{z}+1",
        "1-{z}",
        "{z}-Rational(1,3)",
        "Add({z},1)",
        "Add(1,{z})",
        "binomial({z},Rational(1,3))",
        "binomial({z},Rational(3,4))",
        "binomial({z},Rational(-1,2))",
        "binomial(2,{z})",
        "Piecewise((0,Le({z},x-1)),(1,True))",
        "Piecewise((0,Eq(x+1,{z})),(1,True))",
        "Piecewise((0,Ge(x-1,{z})),(1,True))",
    ],
)
def test_numeric_float_zero(zero, operation):
    source = operation.format(z=zero)

    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
