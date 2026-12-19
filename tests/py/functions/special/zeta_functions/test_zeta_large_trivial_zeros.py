"""Trivial zeros are decided before narrowing an integer-valued mpf."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "Float('-1e20')",
        "-1/Float('1e-20')",
        "Float(-2**64,60)",
        "Float(-2**65,30)",
        "Float('-2.0')",
        "Float('-4.0')",
        "Float('-1.0')",
        "Float('0.0')",
        "Float('1e10')",
    ],
)
@pytest.mark.parametrize("function", ["zeta", "dirichlet_eta"])
def test_large_trivial_zeros(function, argument):
    def run(module):
        try:
            return module.srepr(eval(f"{function}({argument})", public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
