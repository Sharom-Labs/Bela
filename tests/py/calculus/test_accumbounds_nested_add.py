"""Nested unevaluated Adds join the bounds coefficient at every depth."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "bounds", ["cos(oo)", "tan(-oo)", "AccumBounds(0,oo)", "AccumBounds(1,2)"]
)
@pytest.mark.parametrize(
    "form",
    [
        "((1-x)+A)+x",
        "(1+x)+A+1",
        "(1-x)+A+1",
        "(y+1+A)-1",
        "A+(x+1)+x",
        "Ei(A+(x+1)+x)",
        "(A+(x+1))+(y+2)",
        "Add(Add(A,Add(x,1,evaluate=False),evaluate=False),y,2)",
        "Add(Add(A,Add(Float('0.1',5),x,evaluate=False),evaluate=False),Float('0.2',30))",
        "(A+(x+1))+nan",
        "(A+(x+1))+oo",
        "(A+(x+1))+zoo",
    ],
)
def test_accumbounds_nested_add(bounds, form):
    def run(module):
        env = public(module)
        env.update(zip("xy", module.symbols("x y")))
        try:
            env["A"] = eval(bounds, env)
            return "ok", module.srepr(eval(form, env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (bounds, form)
