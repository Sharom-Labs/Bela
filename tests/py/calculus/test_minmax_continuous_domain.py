"""Min/Max are Expr subclasses, not members of atoms(Function)."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Min(0,x)",
        "Max(0,x)",
        "Min(1,x)",
        "Max(1,x)",
        "Min(log(x),1)",
        "Max(log(x),1)",
        "Min(sqrt(x),2)",
        "Max(sqrt(x),2)",
        "Min(x,1/x)",
        "Max(x,1/x)",
    ],
)
@pytest.mark.parametrize("domain", ["S.Reals", "Interval(-2,2)"])
def test_minmax_continuous_domain(source, domain, sympy_reference):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        ns["x"] = x
        continuous_domain = import_module(
            module.__name__ + ".calculus.util"
        ).continuous_domain
        return module.srepr(continuous_domain(eval(source, ns), x, eval(domain, ns)))

    expected = sympy_reference.expected_value(
        (
            "test_minmax_continuous_domain",
            source,
            domain,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, domain)


@pytest.mark.parametrize(
    "source",
    [
        "Min(x,0)<=-1",
        "Min(1,x)>2",
        "Max(x,0)>=1",
        "Max(1,x)<0",
        "Min(x,0)<-1",
        "Min(1,x)>=2",
        "Max(x,0)>1",
        "Max(1,x)<=0",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "simplify(Piecewise((2,condition),(0,True)))",
        "_solve_inequality(condition,x)",
    ],
)
def test_minmax_piecewise_inequality(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["_solve_inequality"] = import_module(
            module.__name__ + ".solvers.inequalities"
        )._solve_inequality
        ns["condition"] = eval(source, ns)
        return module.srepr(eval(operation, ns))

    expected = sympy_reference.expected_value(
        (
            "test_minmax_piecewise_inequality",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)


@pytest.mark.parametrize("condition", ["Max(1,2*x)<x", "Min(-1,2*x)>x"])
@pytest.mark.parametrize("direction", ["+", "-", "+-"])
def test_minmax_piecewise_limit(condition, direction, sympy_reference):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        ns["x"] = x
        f = module.Piecewise((0, eval(condition, ns)), (x, True))
        return module.srepr(module.limit(f, x, 0, dir=direction))

    expected = sympy_reference.expected_value(
        (
            "test_minmax_piecewise_limit",
            condition,
            direction,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (condition, direction)
