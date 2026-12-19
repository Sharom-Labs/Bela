"""Mod's quotient uses Expr.__int__'s precision-limited round(2)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integer_kernel_adoptions import integer_kernel_expected
from module_namespace import public


@pytest.mark.parametrize("digits", [5, 15, 30, 60])
@pytest.mark.parametrize(
    "source",
    [
        'Mod(E,Float("1e-20",{d}))',
        'Mod(-E,Float("1e-20",{d}))',
        'Mod(E,-Float("1e-20",{d}))',
        'Mod(Ei(1),Float("1e-20",{d}))',
        'Mod(Float("2.0e+10",{d}),2**Rational(3,2))',
        'Mod(tan(2),exp(100/Float("-2.5",{d})))',
        'Mod(2**64+1+pi+Float("0.5",{d}),1)',
        'Mod(pi+Float("0.01",{d}),2)',
        'Mod(Float("1.01",{d})*pi,2)',
        'Mod(Float("0.005",{d})*pi,1)',
        'Mod(-Float("1.01",{d})*pi,2)',
        'Mod(Float("1.01",{d})*(1+I/1000),2)',
    ],
)
def test_mod_quotient_float_rounding(digits, source):
    source = source.format(d=digits)

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = integer_kernel_expected(
        ("test_mod_quotient_float_rounding", source), run(sympy)
    )
    assert run(sympy_bela) == expected, source
