"""Basic._xreplace: public child order, changed flags and constructor errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source", ["Max(x,sqrt(x))", "Min(0,loggamma(x))", "Max(0,x**2)", "Min(x,-x)"]
)
@pytest.mark.parametrize("target", ["-1", "-oo", "oo", "zoo", "I", "0", "1"])
def test_xreplace_constructor_errors(source, target):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(
                eval(source, ns).xreplace({ns["x"]: module.sympify(eval(target, ns))})
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (source, target)


@pytest.mark.parametrize(
    "source",
    [
        'x**x-(Float("1.0",30)+x)',
        "(x-1)*(100/x)",
        "(x-1)*(1000/x)",
        "(x+1)*(100/x)",
        'x**2-x+Float("1.0",30)',
    ],
)
@pytest.mark.parametrize(
    "target", ["Integer(1)", "Integer(2)", 'Float("2.0e10")', 'Float("1.25",30)']
)
def test_xreplace_numeric_argument_order(source, target):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        return module.srepr(eval(source, ns).xreplace({ns["x"]: eval(target, ns)}))

    assert run(sympy_bela) == run(sympy), (source, target)


@pytest.mark.parametrize("nested", [False, True])
def test_xreplace_does_not_visit_replaced_children(nested):
    def run(module):
        x = module.Symbol("x")
        f = module.sin(module.Max(x, module.sqrt(x)))
        source = f + 1 if nested else f
        return module.srepr(source.xreplace({f: module.Integer(0), x: module.I}))

    assert run(sympy_bela) == run(sympy)


def test_xreplace_keeps_distinct_subs_argument_forms():
    def run(module):
        x = module.Symbol("x")
        a = module.Dummy("a", dummy_index=10)
        b = module.Dummy("b", dummy_index=11)
        f = module.Tuple(
            module.Subs(module.sin(a), a, x), module.Subs(module.sin(b), b, x)
        )
        return module.srepr(f.xreplace({x: module.Integer(1)}))

    assert run(sympy_bela) == run(sympy)
