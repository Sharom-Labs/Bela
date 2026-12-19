"""log.eval consults algebraic assumptions, including NumberSymbols."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "constant", ["GoldenRatio", "TribonacciConstant", "sqrt(2)", "pi", "E"]
)
@pytest.mark.parametrize(
    "source",
    [
        "log(sqrt(-a))",
        "log(I*sqrt(a))",
        "log(-I*sqrt(a))",
        "log(I*(1+a))",
        "log(a*(1+I))",
        "log(sqrt(a)+I*sqrt(a))",
        "atan2(a,I)",
        "atan2(a,-I)",
    ],
)
def test_log_algebraic_constants(constant, source):
    def run(module):
        env = public(module)
        env["a"] = eval(constant, env)
        return module.srepr(eval(source, env))

    assert run(sympy_bela) == run(sympy), (constant, source)
