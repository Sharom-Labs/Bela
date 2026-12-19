"""Symbolic factoring treats infinities/NaN as Numbers, unlike zoo."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "oo*exp(1+x)",
        "-oo*exp(1+x)",
        "oo*exp(2+x)",
        "-oo*exp(2+x)",
        "gamma(-1)-oo*I",
        "gamma(-1)+oo*I",
        "oo*I",
        "-oo*I",
        "nan",
        "zoo",
        "zoo*exp(1+x)",
        "2*exp(1+x)",
        'Float("2.5")*exp(1+x)',
        "Pow(oo,x,evaluate=False)",
        "Pow(-oo,x,evaluate=False)",
        "Pow(nan,x,evaluate=False)",
        "Pow(zoo,x,evaluate=False)",
    ],
)
@pytest.mark.parametrize("operation", ["factor", "sqf"])
def test_factor_number_class(source, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = getattr(module, operation)(eval(source, ns))
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, operation)
