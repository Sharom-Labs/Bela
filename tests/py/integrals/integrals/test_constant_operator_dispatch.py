"""Antiderivatives use Python's multiplication override, not Mul(...)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "tan(oo)",
        "tan(-oo)",
        "cot(oo)",
        "cot(-oo)",
        "sec(oo)",
        "sec(-oo)",
        "csc(oo)",
        "csc(-oo)",
        "1/sin(oo)",
        "1/cos(-oo)",
        "AccumBounds(-oo,oo)",
        "AccumBounds(0,oo)",
        "AccumBounds(-1,1)",
        "AccumBounds(1,2)",
        'Float("-0.0",30)',
        'Float("1.25",30)',
    ],
)
@pytest.mark.parametrize(
    "assumptions", ["", "real=True", "positive=True", "negative=True"]
)
@pytest.mark.parametrize("operation", ["integrate(f,x)", "Integral(f,x).doit()"])
def test_constant_operator_dispatch(source, assumptions, operation):
    def run(module):
        ns = public(module)
        ns["x"] = eval(f'Symbol("x",{assumptions})', ns)
        try:
            ns["f"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    spec = {
        "kind": "constant_integral",
        "source": source,
        "assumptions": assumptions,
        "operation": operation,
    }
    assert run(sympy_bela) == expected_composition(spec, run(sympy)), (
        source,
        assumptions,
        operation,
    )
