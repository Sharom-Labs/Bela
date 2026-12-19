"""Numeric radical gcd extraction keeps the inexact domain's precision."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize(
    "form",
    [
        "sqrt(sqrt(2)*Float('0.1',{p}))",
        "sqrt(Float('-2.5',{p})*root(2,3))",
        "(2**Rational(3,2)*Float('1.0',{p}))**Rational(3,2)",
        "sqrt(Float('0.1',{p}),evaluate=False)*root(2,4)",
        "root(Float('0.1',{p}),3,evaluate=False)*sqrt(6)",
        "sqrt(Float('0.1',{p}),evaluate=False)*root(Float('0.2',5),3,evaluate=False)",
    ],
)
def test_float_radical_gcd_precision(precision, form):
    source = form.format(p=precision)

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
