"""Term.as_expr reconstructs quotients and coefficients with operators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("denominator", ["pi", "E", "p", "-p", "r", "x"])
@pytest.mark.parametrize(
    "operation",
    [
        "factor_terms(e)",
        "factor_terms(e,fraction=True)",
        "gcd_terms(e,fraction=False)",
        "cancel(e)",
    ],
)
def test_factor_term_bounds_operators(denominator, operation):
    def run(module):
        ns = public(module)
        ns.update(
            p=module.Symbol("p", positive=True),
            r=module.Symbol("r", real=True),
            x=module.Symbol("x"),
        )
        denominator_value = eval(denominator, ns)
        ns["e"] = module.Add(
            -1, module.Mul(module.AccumBounds(-1, 1), denominator_value**-1)
        )
        try:
            return module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("function", ["sin", "cos"])
@pytest.mark.parametrize("point", ["oo", "-oo"])
@pytest.mark.parametrize("denominator", ["pi", "-pi"])
def test_oscillatory_limit_shifted_bounds(function, point, denominator):
    def run(module):
        ns = public(module)
        x = ns["x"] = module.Symbol("x")
        expression = eval(f"-1+{function}(x)/({denominator})", ns)
        return module.srepr(module.limit(expression, x, eval(point, ns)))

    assert run(sympy_bela) == run(sympy)
