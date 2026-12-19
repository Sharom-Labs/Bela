"""Zero times a noncommuting sum still runs Mul's infinite-Add check."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "term", ["zoo-B", "B+oo", "B-oo", "B+I*oo", "B+1", "B+Integral(x,(x,0,oo))"]
)
@pytest.mark.parametrize(
    "form",
    ["0*({a})", "({a})*0", "Mul(0,{a})", "Mul({a},0)", "Mul(0,{a},B)", "Mul({a},0,B)"],
)
def test_zero_noncommutative_infinity_sum(term, form):
    source = form.format(a=term)

    def run(module):
        env = public(module)
        env["B"] = module.Symbol("B", commutative=False)
        env["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
