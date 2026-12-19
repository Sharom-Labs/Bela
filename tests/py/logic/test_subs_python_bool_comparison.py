"""And/Or compare substituted args to Python bools before re-raising TypeError."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "And(Gt(polygamma(0,x),0),x)",
        "Or(Gt(polygamma(0,x),0),x)",
        "And(Gt(1/(x-1),0),x)",
        "Or(Gt(1/(x-1),0),x)",
        "And(Gt(log(x),0),x)",
        "Or(Gt(log(x),0),x)",
    ],
)
@pytest.mark.parametrize(
    "target",
    ["Integer(-1)", "Integer(0)", "Integer(1)", "Integer(2)", "Float(0)", "Float(1)"],
)
def test_subs_python_bool_comparison(source, target):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns).subs(ns["x"], eval(target, ns)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, target)


@pytest.mark.parametrize("is_and", [False, True])
@pytest.mark.parametrize("value", [False, True])
def test_subs_boolean_argument_controls(is_and, value):
    def run(module):
        x = module.Symbol("x")
        f = module.Function("F")
        op = module.And if is_and else module.Or
        expr = op(module.Gt(f(x), 0), x)
        return module.srepr(expr.subs(x, module.true if value else module.false))

    assert run(sympy_bela) == run(sympy)
