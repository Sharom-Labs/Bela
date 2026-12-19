"""Reciprocal trig evaluation retains accumulation-bounds arithmetic."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["sec", "csc", "sin", "cos", "tan", "cot"])
@pytest.mark.parametrize(
    "argument",
    [
        "tan(oo)",
        "cot(-oo)",
        "cos(oo)",
        "sin(-oo)",
        "AccumBounds(0,pi/4)",
        "AccumBounds(pi/4,pi/3)",
        "AccumBounds(-pi/4,pi/4)",
        "oo",
        "-oo",
        "zoo",
        "nan",
        "I*oo",
    ],
)
def test_accumbounds_reciprocal_trig(function, argument):
    source = f"{function}({argument})"

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
