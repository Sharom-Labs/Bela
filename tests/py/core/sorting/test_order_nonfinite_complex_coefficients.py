"""as_terms' complex coefficients include nonfinite real/imaginary parts."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "LambertW(-oo)-1",
        "LambertW(-oo)+x+1",
        "1+x*(I+oo)",
        "1+x*(I-oo)",
        "r+r*(I+oo)",
        "r+r*(I-oo)",
        "1+x*(2+I*oo)",
        "1+x*(2-I*oo)",
        "1+2*sqrt(pi)*(I-oo)/(gamma(-x/2)*gamma(x/2+S.Half))",
    ],
)
def test_order_nonfinite_complex_coefficients(source):
    def run(module):
        env = public(module)
        env.update(x=module.Symbol("x"), r=module.Symbol("r", real=True))
        value = eval(source, env)
        return module.srepr(value), str(value), repr(value.as_terms())

    assert run(sympy_bela) == run(sympy), source
