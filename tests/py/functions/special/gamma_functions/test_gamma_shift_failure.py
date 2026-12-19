"""Gamma must propagate a failing integer shift before using its result."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "1+legendre(cosh(Integer(18446744073709551617)),0)",
        "gamma(cosh(Integer(18446744073709551617))).evalf()",
        "gamma(exp(Integer(18446744073709551617))).evalf()",
        "(1/gamma(exp(Integer(18446744073709551617)))).evalf()",
        "gamma(-exp(Integer(18446744073709551617))).evalf()",
        "gamma(oo).evalf()",
        "gamma(-oo).evalf()",
        "gamma(nan).evalf()",
        "gamma(exp(1)).evalf()",
    ],
)
def test_gamma_shift_failure(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
