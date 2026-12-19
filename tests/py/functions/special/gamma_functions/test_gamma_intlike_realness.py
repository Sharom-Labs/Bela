"""Gamma's realness handler must run as_int(strict=False), not just facts."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integer_kernel_adoptions import integer_kernel_expected
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "0**gamma(LambertW(nan))",
        "gamma(LambertW(nan)).is_real",
        "gamma(sin(nan)).is_real",
        "gamma(cos(oo)).is_real",
        "gamma(LambertW(oo)).is_real",
        "gamma(LambertW(-oo)).is_real",
        "gamma(LambertW(zoo)).is_real",
        "gamma(LambertW(I*oo)).is_real",
        "gamma(sin(1)).is_real",
        "gamma(sqrt(2)).is_real",
        "gamma(I).is_real",
        "gamma(Float(0)).is_real",
        "gamma(Float(-1)).is_real",
        'gamma(Symbol("k",integer=True,nonpositive=True)).is_real',
    ],
)
def test_gamma_intlike_realness(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = integer_kernel_expected(
        ("test_gamma_intlike_realness", source), run(sympy)
    )
    assert run(sympy_bela) == expected, source
