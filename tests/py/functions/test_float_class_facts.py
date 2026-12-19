"""Float's explicit rational/irrational None attributes shadow deductions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "value", ["Float('0.0')", "Float('-0.0',60)", "Float('1.0')", "Float('0.5')"]
)
@pytest.mark.parametrize(
    "expression",
    [
        "{v}",
        "Piecewise((Rational(7,3),x),({v},True))",
        "Piecewise((pi,x),({v},True))",
        "Piecewise((Integer(0),x),({v},True))",
        "Piecewise((sqrt(2),x),({v},True))",
    ],
)
def test_float_class_facts(value, expression):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        e = eval(expression.format(v=value), ns)
        names = [
            "integer",
            "zero",
            "rational",
            "irrational",
            "algebraic",
            "even",
            "odd",
            "real",
            "finite",
        ]
        return [getattr(e, "is_" + name) for name in names]

    assert run(sympy_bela) == run(sympy)
