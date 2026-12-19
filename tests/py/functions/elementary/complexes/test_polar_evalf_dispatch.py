"""Polar numerical overrides must run before generic mpmath conversion."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "exp_polar(I*oo)",
        "exp_polar(-I*oo)",
        "exp_polar(I*pi)",
        "exp_polar(-I*pi)",
        "exp_polar(2*I*pi)",
        "exp_polar(-2*I*pi)",
        "exp_polar(1+I*oo)",
        "exp_polar(1-I*oo)",
        "exp_polar(I)",
        "exp_polar(-I)",
        "exp_polar(1)",
        "exp_polar(x)",
        "exp_polar(nan)",
        "exp_polar(zoo)",
        "polar_lift(1+I)",
        "periodic_argument(1+I,2*pi)",
        "principal_branch(1+I,2*pi)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "value.evalf()",
        "srepr(1+value)",
        "factor(1+value)",
    ],
)
def test_polar_evalf_dispatch(source, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["value"] = eval(source, ns)
            result = eval(operation, ns)
            return "ok", result if isinstance(result, str) else module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, operation)
