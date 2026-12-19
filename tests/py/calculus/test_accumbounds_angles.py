"""Constant bounds are not scalar numbers in arg/atan2 evaluation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "value",
    [
        "cos(oo)",
        "sin(-oo)",
        "tan(oo)",
        "AccumBounds(0,1)",
        "AccumBounds(1,2)",
        "AccumBounds(-2,-1)",
        "AccumBounds(-oo,0)",
        "I*AccumBounds(-1,1)",
        "1+I*AccumBounds(-1,1)",
        "sqrt(2)",
        "I",
        "oo",
        "zoo",
        "nan",
    ],
)
@pytest.mark.parametrize(
    "form",
    ["arg(A)", "atan2(A,0)", "atan2(0,A)", "atan2(A,1)", "atan2(1,A)", "arg(2*A)"],
)
def test_accumbounds_angles(value, form):
    def run(module):
        env = public(module)
        try:
            env["A"] = eval(value, env)
            return "ok", module.srepr(eval(form, env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (value, form)
