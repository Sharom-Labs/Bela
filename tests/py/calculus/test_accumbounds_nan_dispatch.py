"""NaN arithmetic overrides Expr's reflected-priority dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "bounds",
    ["AccumBounds(-1,1)", "AccumBounds(-oo,oo)", "AccumBounds(0,oo)", "cos(-oo)"],
)
@pytest.mark.parametrize("value", ["nan", "oo", "-oo", "I"])
@pytest.mark.parametrize("operator", ["+", "-", "*", "/"])
@pytest.mark.parametrize("reflected", [False, True])
def test_accumbounds_nan_operator_dispatch(bounds, value, operator, reflected):
    a, b = (bounds, value) if reflected else (value, bounds)
    source = f"({a}){operator}({b})"

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == corrected(("bounds.real-scalar", source), run(sympy)), source
