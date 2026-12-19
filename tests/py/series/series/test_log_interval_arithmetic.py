"""Log's series accumulator uses interval arithmetic after cancellation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "expression,point",
    [
        ("log(-fresnelc(x))", "oo"),
        ("log(-fresnels(x))", "oo"),
        ("log(fresnels(x))", "-oo"),
    ],
)
@pytest.mark.parametrize("n", [2, 4, 6])
def test_log_interval_series(expression, point, n, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        return module.srepr(
            module.series(eval(expression, ns), ns["x"], eval(point, ns), n)
        )

    expected = sympy_reference.expected_value(
        (
            "test_log_interval_series",
            expression,
            point,
            n,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
