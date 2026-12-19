"""Ordered printing splits -oo into the -1 and oo factors, as args_cnc does."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "-oo/x",
        "-oo/(x+1)",
        "-oo/x**2",
        "oo/x",
        "-1/x",
        "-2/x",
        '-Float("1.0")/x',
        "-oo*A/x",
    ],
)
@pytest.mark.parametrize("order", ["lex", "none", "old"])
@pytest.mark.parametrize("unicode", [False, True])
def test_negative_infinity_factors(source, order, unicode):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), A=module.Symbol("A", commutative=False))
        return module.pretty(eval(source, ns), order=order, use_unicode=unicode)

    assert run(sympy_bela) == run(sympy), (source, order, unicode)
