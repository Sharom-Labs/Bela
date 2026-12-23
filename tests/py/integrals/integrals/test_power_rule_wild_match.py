"""Integral's elementary power rule uses Wild matching, not linearity tests."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "integrate(1/(zoo-x),x)",
        "integrate(1/(gamma(0)-x),x)",
        "integrate(sqrt(exp(x)+zoo),x)",
        "integrate(sqrt(exp(x)+zoo),x,risch=False)",
        "integrate((x**x+zoo)**2,x)",
        "integrate((x**x+zoo)**2,x,risch=False)",
        "integrate(1/(x**x+zoo),x)",
        "integrate(1/(x**x+zoo),x,risch=False)",
        "integrate((2*x+1)**y,x)",
        'integrate((2*x+1)**y,x,conds="none")',
        "integrate((x**2+1)**-1,x)",
    ],
)
def test_power_rule_wild_match(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    actual, expected = outcome(sympy_bela), outcome(sympy)
    if source == "integrate((2*x+1)**y,x)":
        x, y = sympy_bela.symbols("x y")
        assert_same_or_as_good((2 * x + 1) ** y, x, actual, expected)
    else:
        assert actual == expected
