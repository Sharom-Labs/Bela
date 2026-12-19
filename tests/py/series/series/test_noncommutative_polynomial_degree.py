"""Series' degree shortcut must preserve polynomial conversion failures."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "B*(x+1)",
        "(B+1)*x",
        "-(x+B)",
        "-(1+B*x)",
        "B*x",
        "B*x**2",
        "(x+1)*B*A",
        "(x+1)**2*B",
        "(x+1)*y",
        "(y+1)*x",
        "B*(sin(x)+1)",
        "B*(exp(x)+1)",
    ],
)
@pytest.mark.parametrize("n", [1, 2, 4, 6])
@pytest.mark.parametrize("method", ["series", "nseries"])
def test_noncommutative_polynomial_degree(source, n, method, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            expr = eval(source, ns)
            result = getattr(expr, method)(ns["x"], 0, n)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_noncommutative_polynomial_degree",
            source,
            n,
            method,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, n, method)
