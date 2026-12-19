"""An early power overflow must stop Catalan's later gamma evaluation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "catalan(cosh(Integer(18446744073709551617)))+1",
        "catalan(cosh(Integer(-18446744073709551617)))+1",
        "catalan(cosh(Integer(18446744073709551617))).evalf()",
        "catalan(cosh(1))+1",
        "catalan(cosh(0))+1",
        "catalan(oo)+1",
        "catalan(-oo)+1",
        "catalan(zoo)+1",
        "catalan(nan)+1",
    ],
)
def test_catalan_numeric_failure(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
