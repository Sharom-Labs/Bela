"""The Hurwitz fixed-point sum checks primesieve's Python list length."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "1+polygamma(I*pi,2**64+1)",
        "polygamma(I*pi,2**64+1).evalf(15)",
        "polygamma(I,2**64+1).evalf(15)",
        "polygamma(I*pi,2**64+1).evalf(2)",
        "zeta(1+I*pi,2**64+1).evalf(15)",
        "zeta(1+I*pi,2**64+1).evalf(2)",
        "polygamma(I*pi,2).evalf(15)",
        "zeta(1+I*pi,2).evalf(15)",
    ],
)
def test_hurwitz_sieve_length(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
