"""Bounds division must be validated during multiplicative extraction."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "bounds",
    [
        "AccumBounds(-1,1)",
        "AccumBounds(-oo,oo)",
        "AccumBounds(1,2)",
        "AccumBounds(-2,-1)",
        "AccumBounds(0,oo)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "Si({b})",
        "Ci({b})",
        "Shi({b})",
        "Chi({b})",
        "({b}).extract_multiplicatively(I)",
        "({b}).extract_multiplicatively(polar_lift(-1))",
        "({b}).extract_multiplicatively(-1)",
        "({b}).extract_multiplicatively(2)",
    ],
)
def test_trig_integral_bounds(bounds, operation):
    source = operation.format(b=bounds)

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
