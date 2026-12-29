"""Do not keep evaluating or lose numerical errors at later expression steps."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "polygamma(Rational(1,3),-oo)-1",
        "Eq(besselj(Integer(18446744073709551617),Integer(18446744073709551617)),0)",
        'Ge(assoc_legendre(Float("2.0e+10",5),1,2),Symbol("x")**-2)',
        'Ne(assoc_legendre(Float("2.0e+10",30),1,2),-7/Float("2.0e+10"))',
        'Ge(chebyshevt(Float("2.0e+10",60),100),rf(Symbol("y"),Symbol("p",positive=True)))',
    ],
)
def test_numeric_failure_short_circuit(source, sympy_reference):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    if "-oo" in source:
        # No value, and so no failure either: the sum stays as written.
        assert run(sympy_bela) == (
            "ok",
            "Add(Integer(-1), polygamma(Rational(1, 3), -oo))",
        )
        return
    expected = sympy_reference.expected_value(source, lambda: run(sympy))
    assert run(sympy_bela) == expected, source
