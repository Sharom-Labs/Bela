"""TR10 addition formulas must use AccumBounds arithmetic dispatch."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["sin", "cos"])
@pytest.mark.parametrize(
    "argument", ["oo+I", "oo-I", "-oo+I", "-oo-I", "oo+2*I", "x+y+z", "oo+I+x"]
)
@pytest.mark.parametrize("first", [True, False])
def test_tr10_bounds_operators(function, argument, first):
    def run(module):
        ns = public(module)
        ns.update({n: module.Symbol(n) for n in ["x", "y", "z"]})
        e = eval(f"{function}({argument})", ns)
        transform = import_module(module.__name__ + ".simplify.fu").TR10
        try:
            return module.srepr(transform(e, first=first))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)
