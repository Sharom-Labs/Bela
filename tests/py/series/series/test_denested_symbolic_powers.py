"""The unchanged exponential fallback returns the denested Pow, not its input."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(x*x)**n",
        "(2*x)**(2/y)",
        "(3*x)**(3/y)",
        "(x**3)**y",
        "((-x)**2)**n",
        "(-2*x)**(2/y)",
        "x**y",
        "cbrt(x**z)",
    ],
)
@pytest.mark.parametrize("n", [1, 4])
@pytest.mark.parametrize("method", ["series", "nseries"])
@pytest.mark.parametrize("positive_x", [False, True])
def test_denested_symbolic_powers(source, n, method, positive_x, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x", **({"positive": True} if positive_x else {})),
            y=module.Symbol("y"),
            z=module.Symbol("z"),
            n=module.Symbol("n", negative=True),
        )
        try:
            result = getattr(eval(source, ns), method)(ns["x"], 0, n)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_denested_symbolic_powers",
            source,
            n,
            method,
            positive_x,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, n, method, positive_x)
