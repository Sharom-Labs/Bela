"""Gcd extraction must not reconstruct deliberately factored exponents."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "1+x**(-1-I)",
        "y+x**(-1-I)",
        "1+x**(-2-I)",
        "1+x**(-1-y)",
        "1+exp(-x-2)",
        "x**(-1-I)+x**(-2-I)",
        "1+x**(1+I)",
        "1+x**(-1-sqrt(2))",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "factor_terms(value)",
        "factor_terms(value,radical=True)",
        "factor_terms(value,sign=False)",
        "factor_terms(value,clear=True)",
        "cancel(value)",
    ],
)
def test_factor_terms_special_exponents(source, operation):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["value"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, operation)


@pytest.mark.parametrize(
    "source",
    [
        "1/x+1+x**(-1-x)",
        "1/x+2+x**(-2-x)",
        "1/x+1+x**(-1-y)",
    ],
)
def test_simplify_factored_exponent(source):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        return module.srepr(module.simplify(eval(source, ns)))

    assert run(sympy_bela) == run(sympy)
