"""ComplexField factorization converts to QQ_I before factoring."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        'factor(I*x-airyai(Float("2.0e10",5)))',
        'factor(I*x+airyai(Float("2.0e10",5)))',
        'factor(-I*x-airyai(Float("2.0e10",5)))',
        'factor(I*x+Float("1e-1000000000000000",5))',
        'factor(I*x-Float("1e-1000000000000000",5))',
        'Poly(I*x+Float("1e-1000000000000000",5),x).factor_list()',
        'factor(I*x+Float("0.1",5))',
        'factor(I*x-Float("0.1",30))',
        'factor(I*x+Float("1.25",5))',
        'factor((x+I*Float("0.5"))**2)',
        'factor(x**2+I*Float("0.25"))',
        'Poly((x+I*Float("0.5"))**2,x).factor_list()',
        'factor(x**2+Float("0.25"))',
        "factor(I*x+Rational(1,4))",
    ],
)
def test_factor_complex_field_exact_conversion(source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), source
