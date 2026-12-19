"""Term's coefficient split must distinguish finite and extended negativity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "oo*x-oo",
        "oo*I-oo",
        "oo*x+oo",
        "-oo*x-oo",
        "-oo*(E+x)",
        "atan(I)*(sqrt(-1)+1)",
        "-oo*(Rational(7,3)+x)",
        '-Float("2.5")*x-Float("2.5")',
        "zoo*x+zoo",
        "nan*x+1",
    ],
)
@pytest.mark.parametrize("operation", ["factor_terms(e)", "simplify(e)"])
def test_term_nonfinite_sign(source, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["e"] = eval(source, ns)
        return module.srepr(eval(operation, ns))

    assert run(sympy_bela) == run(sympy), (source, operation)
