"""NaN's own division does not evaluate a symbolic bounds reciprocal."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "bounds", ["sin(oo)", "tan(-oo)", "AccumBounds(0,oo)", "AccumBounds(1,2)"]
)
@pytest.mark.parametrize(
    "denominator",
    ["A", "A+r", "A+x", "A+p", "x*A", "A**x", "1/(A+r)", "r", "0", "oo", "zoo", "nan"],
)
def test_nan_division_bounds(bounds, denominator):
    def run(module):
        env = public(module)
        env.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            p=module.Symbol("p", positive=True),
        )
        try:
            env["A"] = eval(bounds, env)
            return "ok", module.srepr(eval("nan/(" + denominator + ")", env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (bounds, denominator)
