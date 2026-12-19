"""as_terms' complex coefficient overflow follows the running interpreter."""

import math

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(3+I)**((6+E)**3)",
        "(3-I)**((6+E)**3)",
        "(3+I)**((5+E)**3)",
        "(3+I)**((7+E)**3)",
        "(2+I)**((6+E)**3)",
        "(2-I)**((6+E)**3)",
        "(3+I)**((2+E)**2)",
    ],
)
@pytest.mark.parametrize(
    "operation", ["srepr(f)", "str(f)", "latex(f)", "f.as_terms()"]
)
def test_complex_term_overflow(source, operation):
    def canonical(value):
        if isinstance(value, tuple):
            return tuple(canonical(x) for x in value)
        if isinstance(value, list):
            return [canonical(x) for x in value]
        if isinstance(value, float):
            if math.isnan(value):
                return "nan"
            return value
        return str(value)

    def run(module):
        ns = public(module)
        ns["f"] = module.expand(eval(source, ns))
        result = eval(operation, ns)
        return canonical(result)

    assert run(sympy_bela) == run(sympy), (source, operation)


@pytest.mark.parametrize("function", ["fresnels", "fresnelc"])
@pytest.mark.parametrize(
    "argument",
    [
        "1+Integer(18446744073709551617)*I",
        "1-Integer(18446744073709551617)*I",
        "1+I",
        "1-I",
    ],
)
def test_fresnel_real_imag_term_order(function, argument):
    def run(module):
        ns = public(module)
        result = eval(f"{function}({argument})", ns).as_real_imag()
        return tuple(module.srepr(part) for part in result)

    assert run(sympy_bela) == run(sympy), (function, argument)
